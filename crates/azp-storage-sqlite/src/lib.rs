use anyhow::{Context, Result};
use async_trait::async_trait;
use azp_core::{
    ApprovalRecord, ApprovalStatus, BlobMeta, Chat, ChatGuardrails, ChatMember, ChatRole,
    ChatType, StoragePort,
};
use azp_protocol::{ApprovalRisk, AzpEnvelope, HubMeta, IdentityProfile};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use std::path::Path;
use std::sync::{Arc, Mutex};
use tokio::task;

const SCHEMA_SQL: &str = r#"
PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;
PRAGMA synchronous = NORMAL;
PRAGMA busy_timeout = 5000;

CREATE TABLE IF NOT EXISTS identities (
    aid TEXT PRIMARY KEY,
    did TEXT NOT NULL UNIQUE,
    phone TEXT NOT NULL UNIQUE,
    kind TEXT NOT NULL,
    profile_json TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS chats (
    id TEXT PRIMARY KEY,
    chat_type TEXT NOT NULL,
    title TEXT NOT NULL,
    pinned_context TEXT,
    guardrails_json TEXT NOT NULL,
    paused INTEGER NOT NULL DEFAULT 0,
    latest_seq INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS chat_members (
    chat_id TEXT NOT NULL,
    aid TEXT NOT NULL,
    role TEXT NOT NULL,
    muted INTEGER NOT NULL DEFAULT 0,
    joined_at INTEGER NOT NULL,
    PRIMARY KEY (chat_id, aid),
    FOREIGN KEY (chat_id) REFERENCES chats(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS envelopes (
    id TEXT PRIMARY KEY,
    chat_id TEXT NOT NULL,
    hub_seq INTEGER NOT NULL,
    ts INTEGER NOT NULL,
    received_ts INTEGER NOT NULL,
    event_type TEXT NOT NULL,
    sender_aid TEXT NOT NULL,
    trace_id TEXT NOT NULL,
    hop_count INTEGER NOT NULL,
    cost_usd REAL NOT NULL DEFAULT 0.0,
    envelope_json TEXT NOT NULL,
    text_body TEXT NOT NULL DEFAULT '',
    UNIQUE (chat_id, hub_seq),
    FOREIGN KEY (chat_id) REFERENCES chats(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_envelopes_chat_seq ON envelopes(chat_id, hub_seq);
CREATE INDEX IF NOT EXISTS idx_envelopes_trace ON envelopes(trace_id);

CREATE VIRTUAL TABLE IF NOT EXISTS envelopes_fts USING fts5(
    id UNINDEXED,
    chat_id UNINDEXED,
    text_body
);

CREATE TABLE IF NOT EXISTS receipts (
    message_id TEXT NOT NULL,
    aid TEXT NOT NULL,
    status TEXT NOT NULL,
    ts INTEGER NOT NULL,
    PRIMARY KEY (message_id, aid)
);

CREATE TABLE IF NOT EXISTS approvals (
    approval_id TEXT PRIMARY KEY,
    chat_id TEXT NOT NULL,
    message_id TEXT NOT NULL,
    requester_aid TEXT NOT NULL,
    action TEXT NOT NULL,
    summary TEXT NOT NULL,
    risk TEXT NOT NULL,
    command TEXT,
    workspace TEXT,
    status TEXT NOT NULL,
    decided_by TEXT,
    comment TEXT,
    created_at INTEGER NOT NULL,
    decided_at INTEGER
);

CREATE INDEX IF NOT EXISTS idx_approvals_status ON approvals(status, created_at);

CREATE TABLE IF NOT EXISTS agent_sessions (
    aid TEXT NOT NULL,
    chat_id TEXT NOT NULL,
    external_session_id TEXT NOT NULL,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (aid, chat_id)
);

CREATE TABLE IF NOT EXISTS blobs (
    blob_id TEXT PRIMARY KEY,
    sha256 TEXT NOT NULL,
    filename TEXT,
    mime_type TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    created_at INTEGER NOT NULL
);
"#;

#[derive(Clone)]
pub struct SqliteStorage {
    conn: Arc<Mutex<Connection>>,
}

impl SqliteStorage {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)
            .with_context(|| format!("failed to open SQLite database at {}", path.display()))?;
        conn.execute_batch(SCHEMA_SQL)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(SCHEMA_SQL)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    async fn with_conn<F, R>(&self, f: F) -> Result<R>
    where
        F: FnOnce(&mut Connection) -> Result<R> + Send + 'static,
        R: Send + 'static,
    {
        let conn = self.conn.clone();
        task::spawn_blocking(move || {
            let mut guard = conn
                .lock()
                .map_err(|_| anyhow::anyhow!("sqlite mutex poisoned"))?;
            f(&mut guard)
        })
        .await?
    }
}

fn load_members(conn: &Connection, chat_id: &str) -> Result<Vec<ChatMember>> {
    let mut stmt = conn.prepare(
        "SELECT chat_id, aid, role, muted, joined_at FROM chat_members WHERE chat_id = ?1 ORDER BY joined_at ASC",
    )?;
    let rows = stmt.query_map(params![chat_id], |row| {
        let role_str: String = row.get(2)?;
        let role = match role_str.as_str() {
            "owner" => ChatRole::Owner,
            "admin" => ChatRole::Admin,
            "observer" => ChatRole::Observer,
            _ => ChatRole::Member,
        };
        Ok(ChatMember {
            chat_id: row.get(0)?,
            aid: row.get(1)?,
            role,
            muted: row.get::<_, i64>(3)? != 0,
            joined_at: row.get(4)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

fn load_chat_row(conn: &Connection, chat_id: &str) -> Result<Option<Chat>> {
    let row = conn
        .query_row(
            "SELECT id, chat_type, title, pinned_context, guardrails_json, paused, latest_seq, created_at FROM chats WHERE id = ?1",
            params![chat_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, i64>(5)?,
                    r.get::<_, i64>(6)?,
                    r.get::<_, i64>(7)?,
                ))
            },
        )
        .optional()?;
    let Some((id, ct, title, pinned_context, guardrails_json, paused, latest_seq, created_at)) =
        row
    else {
        return Ok(None);
    };
    let chat_type = if ct == "dm" {
        ChatType::Dm
    } else {
        ChatType::Group
    };
    let guardrails: ChatGuardrails = serde_json::from_str(&guardrails_json).unwrap_or_default();
    let members = load_members(conn, &id)?;
    Ok(Some(Chat {
        id,
        chat_type,
        title,
        pinned_context,
        guardrails,
        paused: paused != 0,
        created_at,
        latest_seq: latest_seq.max(0) as u64,
        members,
    }))
}

fn parse_approval_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ApprovalRecord> {
    let risk_str: String = row.get(6)?;
    let risk = match risk_str.as_str() {
        "low" => ApprovalRisk::Low,
        "high" => ApprovalRisk::High,
        _ => ApprovalRisk::Medium,
    };
    let status_str: String = row.get(9)?;
    let status = match status_str.as_str() {
        "approved" => ApprovalStatus::Approved,
        "rejected" => ApprovalStatus::Rejected,
        _ => ApprovalStatus::Pending,
    };
    Ok(ApprovalRecord {
        approval_id: row.get(0)?,
        chat_id: row.get(1)?,
        message_id: row.get(2)?,
        requester_aid: row.get(3)?,
        action: row.get(4)?,
        summary: row.get(5)?,
        risk,
        command: row.get(7)?,
        workspace: row.get(8)?,
        status,
        decided_by: row.get(10)?,
        comment: row.get(11)?,
        created_at: row.get(12)?,
        decided_at: row.get(13)?,
    })
}

#[async_trait]
impl StoragePort for SqliteStorage {
    async fn upsert_identity(&self, profile: &IdentityProfile) -> Result<()> {
        let profile = profile.clone();
        self.with_conn(move |conn| {
            let json = serde_json::to_string(&profile)?;
            let kind = serde_json::to_string(&profile.kind)?
                .trim_matches('"')
                .to_string();
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as i64;
            conn.execute(
                "INSERT INTO identities (aid, did, phone, kind, profile_json, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(aid) DO UPDATE SET
                   did = excluded.did,
                   phone = excluded.phone,
                   kind = excluded.kind,
                   profile_json = excluded.profile_json,
                   updated_at = excluded.updated_at",
                params![
                    profile.aid.as_str(),
                    profile.did.as_str(),
                    profile.phone.as_str(),
                    kind,
                    json,
                    now
                ],
            )?;
            Ok(())
        })
        .await
    }

    async fn get_identity_by_aid(&self, aid: &str) -> Result<Option<IdentityProfile>> {
        let aid = aid.to_ascii_lowercase();
        self.with_conn(move |conn| {
            let json: Option<String> = conn
                .query_row(
                    "SELECT profile_json FROM identities WHERE aid = ?1",
                    params![aid],
                    |r| r.get(0),
                )
                .optional()?;
            match json {
                Some(j) => Ok(Some(serde_json::from_str(&j)?)),
                None => Ok(None),
            }
        })
        .await
    }

    async fn get_identity_by_phone(&self, phone: &str) -> Result<Option<IdentityProfile>> {
        let phone = phone.trim().to_string();
        self.with_conn(move |conn| {
            let json: Option<String> = conn
                .query_row(
                    "SELECT profile_json FROM identities WHERE phone = ?1",
                    params![phone],
                    |r| r.get(0),
                )
                .optional()?;
            match json {
                Some(j) => Ok(Some(serde_json::from_str(&j)?)),
                None => Ok(None),
            }
        })
        .await
    }

    async fn list_identities(&self) -> Result<Vec<IdentityProfile>> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare("SELECT profile_json FROM identities ORDER BY kind ASC, aid ASC")?;
            let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
            let mut out = Vec::new();
            for r in rows {
                out.push(serde_json::from_str(&r?)?);
            }
            Ok(out)
        })
        .await
    }

    async fn delete_identity(&self, aid: &str) -> Result<bool> {
        let aid = aid.to_ascii_lowercase();
        self.with_conn(move |conn| {
            let n = conn.execute("DELETE FROM identities WHERE aid = ?1", params![aid])?;
            Ok(n > 0)
        })
        .await
    }

    async fn create_chat(&self, chat: &Chat) -> Result<()> {
        let chat = chat.clone();
        self.with_conn(move |conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let ct = match chat.chat_type {
                ChatType::Dm => "dm",
                ChatType::Group => "group",
            };
            let guardrails_json = serde_json::to_string(&chat.guardrails)?;
            tx.execute(
                "INSERT INTO chats (id, chat_type, title, pinned_context, guardrails_json, paused, latest_seq, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    chat.id,
                    ct,
                    chat.title,
                    chat.pinned_context,
                    guardrails_json,
                    if chat.paused { 1 } else { 0 },
                    chat.latest_seq as i64,
                    chat.created_at
                ],
            )?;
            for m in &chat.members {
                let role = match m.role {
                    ChatRole::Owner => "owner",
                    ChatRole::Admin => "admin",
                    ChatRole::Member => "member",
                    ChatRole::Observer => "observer",
                };
                tx.execute(
                    "INSERT OR REPLACE INTO chat_members (chat_id, aid, role, muted, joined_at)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        chat.id,
                        m.aid,
                        role,
                        if m.muted { 1 } else { 0 },
                        m.joined_at
                    ],
                )?;
            }
            tx.commit()?;
            Ok(())
        })
        .await
    }

    async fn get_chat(&self, chat_id: &str) -> Result<Option<Chat>> {
        let chat_id = chat_id.to_string();
        self.with_conn(move |conn| load_chat_row(conn, &chat_id))
            .await
    }

    async fn list_chats(&self) -> Result<Vec<Chat>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare("SELECT id FROM chats ORDER BY created_at DESC")?;
            let ids: Vec<String> = stmt
                .query_map([], |r| r.get::<_, String>(0))?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            let mut out = Vec::with_capacity(ids.len());
            for id in ids {
                if let Some(c) = load_chat_row(conn, &id)? {
                    out.push(c);
                }
            }
            Ok(out)
        })
        .await
    }

    async fn update_chat_settings(
        &self,
        chat_id: &str,
        title: Option<&str>,
        pinned_context: Option<Option<&str>>,
        guardrails: Option<&ChatGuardrails>,
    ) -> Result<Option<Chat>> {
        let chat_id = chat_id.to_string();
        let title = title.map(str::to_string);
        let pinned_context = pinned_context.map(|opt| opt.map(str::to_string));
        let guardrails = guardrails.cloned();
        self.with_conn(move |conn| {
            if let Some(t) = title {
                conn.execute("UPDATE chats SET title = ?1 WHERE id = ?2", params![t, chat_id])?;
            }
            if let Some(pc) = pinned_context {
                conn.execute(
                    "UPDATE chats SET pinned_context = ?1 WHERE id = ?2",
                    params![pc, chat_id],
                )?;
            }
            if let Some(g) = guardrails {
                let json = serde_json::to_string(&g)?;
                conn.execute(
                    "UPDATE chats SET guardrails_json = ?1 WHERE id = ?2",
                    params![json, chat_id],
                )?;
            }
            load_chat_row(conn, &chat_id)
        })
        .await
    }

    async fn set_chat_paused(&self, chat_id: &str, paused: bool) -> Result<Option<Chat>> {
        let chat_id = chat_id.to_string();
        self.with_conn(move |conn| {
            conn.execute(
                "UPDATE chats SET paused = ?1 WHERE id = ?2",
                params![if paused { 1 } else { 0 }, chat_id],
            )?;
            load_chat_row(conn, &chat_id)
        })
        .await
    }

    async fn add_chat_member(&self, member: &ChatMember) -> Result<()> {
        let m = member.clone();
        self.with_conn(move |conn| {
            let role = match m.role {
                ChatRole::Owner => "owner",
                ChatRole::Admin => "admin",
                ChatRole::Member => "member",
                ChatRole::Observer => "observer",
            };
            conn.execute(
                "INSERT OR REPLACE INTO chat_members (chat_id, aid, role, muted, joined_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    m.chat_id,
                    m.aid,
                    role,
                    if m.muted { 1 } else { 0 },
                    m.joined_at
                ],
            )?;
            Ok(())
        })
        .await
    }

    async fn remove_chat_member(&self, chat_id: &str, aid: &str) -> Result<bool> {
        let chat_id = chat_id.to_string();
        let aid = aid.to_ascii_lowercase();
        self.with_conn(move |conn| {
            let n = conn.execute(
                "DELETE FROM chat_members WHERE chat_id = ?1 AND aid = ?2",
                params![chat_id, aid],
            )?;
            Ok(n > 0)
        })
        .await
    }

    async fn append_envelope(
        &self,
        envelope: &AzpEnvelope,
        hub_domain: &str,
        received_ts: i64,
    ) -> Result<(u64, bool)> {
        let mut envelope = envelope.clone();
        let hub_domain = hub_domain.to_string();
        self.with_conn(move |conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;

            // Idempotent check
            if let Some(existing_seq) = tx
                .query_row(
                    "SELECT hub_seq FROM envelopes WHERE id = ?1",
                    params![envelope.id],
                    |r| r.get::<_, i64>(0),
                )
                .optional()?
            {
                tx.commit()?;
                return Ok((existing_seq as u64, true));
            }

            let new_seq: i64 = tx.query_row(
                "UPDATE chats SET latest_seq = latest_seq + 1 WHERE id = ?1 RETURNING latest_seq",
                params![envelope.to.chat_id],
                |r| r.get(0),
            )?;

            envelope.hub_meta = Some(HubMeta {
                hub_domain,
                hub_seq: new_seq as u64,
                received_ts,
            });

            let event_type = serde_json::to_string(&envelope.event_type)?
                .trim_matches('"')
                .to_string();
            let cost_usd = envelope
                .meta
                .as_ref()
                .and_then(|m| m.cost_usd)
                .unwrap_or(0.0);
            let text_body = envelope.text_summary();
            let envelope_json = serde_json::to_string(&envelope)?;

            tx.execute(
                "INSERT INTO envelopes (id, chat_id, hub_seq, ts, received_ts, event_type, sender_aid, trace_id, hop_count, cost_usd, envelope_json, text_body)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    envelope.id,
                    envelope.to.chat_id,
                    new_seq,
                    envelope.ts,
                    received_ts,
                    event_type,
                    envelope.from.aid.as_str(),
                    envelope.routing.trace_id,
                    envelope.routing.hop_count as i64,
                    cost_usd,
                    envelope_json,
                    text_body,
                ],
            )?;

            if !text_body.is_empty() {
                tx.execute(
                    "INSERT INTO envelopes_fts (id, chat_id, text_body) VALUES (?1, ?2, ?3)",
                    params![envelope.id, envelope.to.chat_id, text_body],
                )?;
            }

            tx.commit()?;
            Ok((new_seq as u64, false))
        })
        .await
    }

    async fn get_envelope(&self, envelope_id: &str) -> Result<Option<AzpEnvelope>> {
        let id = envelope_id.to_string();
        self.with_conn(move |conn| {
            let json: Option<String> = conn
                .query_row(
                    "SELECT envelope_json FROM envelopes WHERE id = ?1",
                    params![id],
                    |r| r.get(0),
                )
                .optional()?;
            match json {
                Some(j) => Ok(Some(serde_json::from_str(&j)?)),
                None => Ok(None),
            }
        })
        .await
    }

    async fn sync_chat(
        &self,
        chat_id: &str,
        since_seq: u64,
        limit: u32,
    ) -> Result<(Vec<AzpEnvelope>, u64)> {
        let chat_id = chat_id.to_string();
        let limit = limit.clamp(1, 500) as i64;
        self.with_conn(move |conn| {
            let latest_seq: i64 = conn
                .query_row(
                    "SELECT latest_seq FROM chats WHERE id = ?1",
                    params![chat_id],
                    |r| r.get(0),
                )
                .optional()?
                .unwrap_or(0);
            let mut stmt = conn.prepare(
                "SELECT envelope_json FROM envelopes
                 WHERE chat_id = ?1 AND hub_seq > ?2
                 ORDER BY hub_seq ASC
                 LIMIT ?3",
            )?;
            let rows = stmt.query_map(params![chat_id, since_seq as i64, limit], |r| {
                r.get::<_, String>(0)
            })?;
            let mut out = Vec::new();
            for r in rows {
                out.push(serde_json::from_str(&r?)?);
            }
            Ok((out, latest_seq.max(0) as u64))
        })
        .await
    }

    async fn recent_envelopes(&self, chat_id: &str, limit: u32) -> Result<Vec<AzpEnvelope>> {
        let chat_id = chat_id.to_string();
        let limit = limit.clamp(1, 200) as i64;
        self.with_conn(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT envelope_json FROM envelopes
                 WHERE chat_id = ?1
                 ORDER BY hub_seq DESC
                 LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![chat_id, limit], |r| r.get::<_, String>(0))?;
            let mut out = Vec::new();
            for r in rows {
                out.push(serde_json::from_str(&r?)?);
            }
            out.reverse();
            Ok(out)
        })
        .await
    }

    async fn search_messages(&self, query: &str, limit: u32) -> Result<Vec<AzpEnvelope>> {
        let query = query.trim().to_string();
        if query.is_empty() {
            return Ok(Vec::new());
        }
        let limit = limit.clamp(1, 100) as i64;
        self.with_conn(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT e.envelope_json
                 FROM envelopes_fts f
                 JOIN envelopes e ON e.id = f.id
                 WHERE envelopes_fts MATCH ?1
                 ORDER BY e.ts DESC
                 LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![query, limit], |r| r.get::<_, String>(0))?;
            let mut out = Vec::new();
            for r in rows {
                out.push(serde_json::from_str(&r?)?);
            }
            Ok(out)
        })
        .await
    }

    async fn trace_cost_usd(&self, trace_id: &str) -> Result<f64> {
        let trace_id = trace_id.to_string();
        self.with_conn(move |conn| {
            let sum: f64 = conn.query_row(
                "SELECT COALESCE(SUM(cost_usd), 0.0) FROM envelopes WHERE trace_id = ?1",
                params![trace_id],
                |r| r.get(0),
            )?;
            Ok(sum)
        })
        .await
    }

    async fn record_receipt(
        &self,
        message_id: &str,
        aid: &str,
        status: &str,
        ts: i64,
    ) -> Result<()> {
        let message_id = message_id.to_string();
        let aid = aid.to_ascii_lowercase();
        let status = status.to_string();
        self.with_conn(move |conn| {
            conn.execute(
                "INSERT INTO receipts (message_id, aid, status, ts)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(message_id, aid) DO UPDATE SET status = excluded.status, ts = excluded.ts",
                params![message_id, aid, status, ts],
            )?;
            Ok(())
        })
        .await
    }

    async fn create_approval(&self, record: &ApprovalRecord) -> Result<()> {
        let r = record.clone();
        self.with_conn(move |conn| {
            let risk = match r.risk {
                ApprovalRisk::Low => "low",
                ApprovalRisk::Medium => "medium",
                ApprovalRisk::High => "high",
            };
            conn.execute(
                "INSERT OR REPLACE INTO approvals
                 (approval_id, chat_id, message_id, requester_aid, action, summary, risk, command, workspace, status, decided_by, comment, created_at, decided_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
                params![
                    r.approval_id,
                    r.chat_id,
                    r.message_id,
                    r.requester_aid,
                    r.action,
                    r.summary,
                    risk,
                    r.command,
                    r.workspace,
                    r.status.as_str(),
                    r.decided_by,
                    r.comment,
                    r.created_at,
                    r.decided_at,
                ],
            )?;
            Ok(())
        })
        .await
    }

    async fn get_approval(&self, approval_id: &str) -> Result<Option<ApprovalRecord>> {
        let id = approval_id.to_string();
        self.with_conn(move |conn| {
            conn.query_row(
                "SELECT approval_id, chat_id, message_id, requester_aid, action, summary, risk, command, workspace, status, decided_by, comment, created_at, decided_at
                 FROM approvals WHERE approval_id = ?1",
                params![id],
                parse_approval_row,
            )
            .optional()
            .map_err(Into::into)
        })
        .await
    }

    async fn list_approvals(
        &self,
        chat_id: Option<&str>,
        status: Option<ApprovalStatus>,
    ) -> Result<Vec<ApprovalRecord>> {
        let chat_id = chat_id.map(str::to_string);
        let status_str = status.map(|s| s.as_str().to_string());
        self.with_conn(move |conn| {
            let mut sql = String::from(
                "SELECT approval_id, chat_id, message_id, requester_aid, action, summary, risk, command, workspace, status, decided_by, comment, created_at, decided_at
                 FROM approvals WHERE 1=1",
            );
            let mut dyn_params: Vec<String> = Vec::new();
            if let Some(cid) = chat_id {
                sql.push_str(" AND chat_id = ?");
                dyn_params.push(cid);
            }
            if let Some(st) = status_str {
                sql.push_str(" AND status = ?");
                dyn_params.push(st);
            }
            sql.push_str(" ORDER BY created_at DESC");

            let mut stmt = conn.prepare(&sql)?;
            let rows = match dyn_params.len() {
                0 => stmt.query_map([], parse_approval_row)?,
                1 => stmt.query_map(params![dyn_params[0]], parse_approval_row)?,
                _ => stmt.query_map(params![dyn_params[0], dyn_params[1]], parse_approval_row)?,
            };
            let mut out = Vec::new();
            for r in rows {
                out.push(r?);
            }
            Ok(out)
        })
        .await
    }

    async fn resolve_approval(
        &self,
        approval_id: &str,
        status: ApprovalStatus,
        decided_by: &str,
        comment: Option<&str>,
        decided_at: i64,
    ) -> Result<Option<ApprovalRecord>> {
        let id = approval_id.to_string();
        let status_str = status.as_str().to_string();
        let decided_by = decided_by.to_string();
        let comment = comment.map(str::to_string);
        self.with_conn(move |conn| {
            conn.execute(
                "UPDATE approvals SET status = ?1, decided_by = ?2, comment = ?3, decided_at = ?4
                 WHERE approval_id = ?5",
                params![status_str, decided_by, comment, decided_at, id],
            )?;
            conn.query_row(
                "SELECT approval_id, chat_id, message_id, requester_aid, action, summary, risk, command, workspace, status, decided_by, comment, created_at, decided_at
                 FROM approvals WHERE approval_id = ?1",
                params![id],
                parse_approval_row,
            )
            .optional()
            .map_err(Into::into)
        })
        .await
    }

    async fn get_agent_session(&self, aid: &str, chat_id: &str) -> Result<Option<String>> {
        let aid = aid.to_ascii_lowercase();
        let chat_id = chat_id.to_string();
        self.with_conn(move |conn| {
            conn.query_row(
                "SELECT external_session_id FROM agent_sessions WHERE aid = ?1 AND chat_id = ?2",
                params![aid, chat_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(Into::into)
        })
        .await
    }

    async fn upsert_agent_session(
        &self,
        aid: &str,
        chat_id: &str,
        external_session_id: &str,
        updated_at: i64,
    ) -> Result<()> {
        let aid = aid.to_ascii_lowercase();
        let chat_id = chat_id.to_string();
        let external_session_id = external_session_id.to_string();
        self.with_conn(move |conn| {
            conn.execute(
                "INSERT INTO agent_sessions (aid, chat_id, external_session_id, updated_at)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(aid, chat_id) DO UPDATE SET
                   external_session_id = excluded.external_session_id,
                   updated_at = excluded.updated_at",
                params![aid, chat_id, external_session_id, updated_at],
            )?;
            Ok(())
        })
        .await
    }

    async fn put_blob_meta(&self, meta: &BlobMeta) -> Result<()> {
        let m = meta.clone();
        self.with_conn(move |conn| {
            conn.execute(
                "INSERT OR REPLACE INTO blobs (blob_id, sha256, filename, mime_type, size_bytes, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![m.blob_id, m.sha256, m.filename, m.mime_type, m.size_bytes as i64, m.created_at],
            )?;
            Ok(())
        })
        .await
    }

    async fn get_blob_meta(&self, blob_id: &str) -> Result<Option<BlobMeta>> {
        let id = blob_id.to_string();
        self.with_conn(move |conn| {
            conn.query_row(
                "SELECT blob_id, sha256, filename, mime_type, size_bytes, created_at FROM blobs WHERE blob_id = ?1",
                params![id],
                |r| {
                    Ok(BlobMeta {
                        blob_id: r.get(0)?,
                        sha256: r.get(1)?,
                        filename: r.get(2)?,
                        mime_type: r.get(3)?,
                        size_bytes: r.get::<_, i64>(4)?.max(0) as u64,
                        created_at: r.get(5)?,
                    })
                },
            )
            .optional()
            .map_err(Into::into)
        })
        .await
    }
}
