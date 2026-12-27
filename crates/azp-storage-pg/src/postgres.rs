use anyhow::Result;
use async_trait::async_trait;
use azp_core::{
    ApprovalRecord, ApprovalStatus, BlobMeta, Chat, ChatGuardrails, ChatMember, ChatRole,
    ChatType, StoragePort,
};
use azp_protocol::{ApprovalRisk, AzpEnvelope, HubMeta, IdentityProfile};
use sqlx::postgres::PgPoolOptions;
use sqlx::{PgPool, Row};

const PG_SCHEMA_STATEMENTS: &[&str] = &[
    r#"CREATE TABLE IF NOT EXISTS identities (
        aid TEXT PRIMARY KEY,
        did TEXT NOT NULL UNIQUE,
        phone TEXT NOT NULL UNIQUE,
        kind TEXT NOT NULL,
        profile_json JSONB NOT NULL,
        updated_at BIGINT NOT NULL
    )"#,
    r#"CREATE TABLE IF NOT EXISTS chats (
        id TEXT PRIMARY KEY,
        chat_type TEXT NOT NULL,
        title TEXT NOT NULL,
        pinned_context TEXT,
        guardrails_json JSONB NOT NULL,
        paused BOOLEAN NOT NULL DEFAULT FALSE,
        latest_seq BIGINT NOT NULL DEFAULT 0,
        created_at BIGINT NOT NULL
    )"#,
    r#"CREATE TABLE IF NOT EXISTS chat_members (
        chat_id TEXT NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
        aid TEXT NOT NULL,
        role TEXT NOT NULL,
        muted BOOLEAN NOT NULL DEFAULT FALSE,
        joined_at BIGINT NOT NULL,
        PRIMARY KEY (chat_id, aid)
    )"#,
    r#"CREATE TABLE IF NOT EXISTS envelopes (
        id TEXT PRIMARY KEY,
        chat_id TEXT NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
        hub_seq BIGINT NOT NULL,
        ts BIGINT NOT NULL,
        received_ts BIGINT NOT NULL,
        event_type TEXT NOT NULL,
        sender_aid TEXT NOT NULL,
        trace_id TEXT NOT NULL,
        hop_count INTEGER NOT NULL,
        cost_usd DOUBLE PRECISION NOT NULL DEFAULT 0.0,
        envelope_json JSONB NOT NULL,
        text_body TEXT NOT NULL DEFAULT '',
        UNIQUE (chat_id, hub_seq)
    )"#,
    r#"CREATE INDEX IF NOT EXISTS idx_pg_envelopes_chat_seq ON envelopes(chat_id, hub_seq)"#,
    r#"CREATE INDEX IF NOT EXISTS idx_pg_envelopes_trace ON envelopes(trace_id)"#,
    r#"CREATE INDEX IF NOT EXISTS idx_pg_envelopes_fts ON envelopes USING GIN (to_tsvector('simple', text_body))"#,
    r#"CREATE TABLE IF NOT EXISTS receipts (
        message_id TEXT NOT NULL,
        aid TEXT NOT NULL,
        status TEXT NOT NULL,
        ts BIGINT NOT NULL,
        PRIMARY KEY (message_id, aid)
    )"#,
    r#"CREATE TABLE IF NOT EXISTS approvals (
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
        created_at BIGINT NOT NULL,
        decided_at BIGINT
    )"#,
    r#"CREATE TABLE IF NOT EXISTS agent_sessions (
        aid TEXT NOT NULL,
        chat_id TEXT NOT NULL,
        external_session_id TEXT NOT NULL,
        updated_at BIGINT NOT NULL,
        PRIMARY KEY (aid, chat_id)
    )"#,
    r#"CREATE TABLE IF NOT EXISTS blobs (
        blob_id TEXT PRIMARY KEY,
        sha256 TEXT NOT NULL,
        filename TEXT,
        mime_type TEXT NOT NULL,
        size_bytes BIGINT NOT NULL,
        created_at BIGINT NOT NULL
    )"#,
];

#[derive(Clone)]
pub struct PostgresStorage {
    pool: PgPool,
}

impl PostgresStorage {
    pub async fn connect(database_url: &str) -> Result<Self> {
        let pool = PgPoolOptions::new()
            .max_connections(20)
            .connect(database_url)
            .await?;
        let storage = Self { pool };
        storage.migrate().await?;
        Ok(storage)
    }

    pub async fn migrate(&self) -> Result<()> {
        for stmt in PG_SCHEMA_STATEMENTS {
            sqlx::query(stmt).execute(&self.pool).await?;
        }
        Ok(())
    }

    async fn load_members(&self, chat_id: &str) -> Result<Vec<ChatMember>> {
        let rows = sqlx::query(
            "SELECT chat_id, aid, role, muted, joined_at FROM chat_members WHERE chat_id = $1 ORDER BY joined_at ASC",
        )
        .bind(chat_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|r| {
                let role_str: String = r.get("role");
                let role = match role_str.as_str() {
                    "owner" => ChatRole::Owner,
                    "admin" => ChatRole::Admin,
                    "observer" => ChatRole::Observer,
                    _ => ChatRole::Member,
                };
                ChatMember {
                    chat_id: r.get("chat_id"),
                    aid: r.get("aid"),
                    role,
                    muted: r.get("muted"),
                    joined_at: r.get("joined_at"),
                }
            })
            .collect())
    }
}

fn map_approval_row(r: &sqlx::postgres::PgRow) -> ApprovalRecord {
    let risk_s: String = r.get("risk");
    let status_s: String = r.get("status");
    ApprovalRecord {
        approval_id: r.get("approval_id"),
        chat_id: r.get("chat_id"),
        message_id: r.get("message_id"),
        requester_aid: r.get("requester_aid"),
        action: r.get("action"),
        summary: r.get("summary"),
        risk: match risk_s.as_str() {
            "low" => ApprovalRisk::Low,
            "high" => ApprovalRisk::High,
            _ => ApprovalRisk::Medium,
        },
        command: r.get("command"),
        workspace: r.get("workspace"),
        status: match status_s.as_str() {
            "approved" => ApprovalStatus::Approved,
            "rejected" => ApprovalStatus::Rejected,
            _ => ApprovalStatus::Pending,
        },
        decided_by: r.get("decided_by"),
        comment: r.get("comment"),
        created_at: r.get("created_at"),
        decided_at: r.get("decided_at"),
    }
}

#[async_trait]
impl StoragePort for PostgresStorage {
    async fn upsert_identity(&self, profile: &IdentityProfile) -> Result<()> {
        let json = serde_json::to_value(profile)?;
        let kind = serde_json::to_string(&profile.kind)?
            .trim_matches('"')
            .to_string();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;
        sqlx::query(
            "INSERT INTO identities (aid, did, phone, kind, profile_json, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6)
             ON CONFLICT (aid) DO UPDATE SET
               did = EXCLUDED.did,
               phone = EXCLUDED.phone,
               kind = EXCLUDED.kind,
               profile_json = EXCLUDED.profile_json,
               updated_at = EXCLUDED.updated_at",
        )
        .bind(profile.aid.as_str())
        .bind(profile.did.as_str())
        .bind(profile.phone.as_str())
        .bind(kind)
        .bind(json)
        .bind(now)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn get_identity_by_aid(&self, aid: &str) -> Result<Option<IdentityProfile>> {
        let row = sqlx::query("SELECT profile_json FROM identities WHERE aid = $1")
            .bind(aid.to_ascii_lowercase())
            .fetch_optional(&self.pool)
            .await?;
        match row {
            Some(r) => {
                let v: serde_json::Value = r.get("profile_json");
                Ok(Some(serde_json::from_value(v)?))
            }
            None => Ok(None),
        }
    }

    async fn get_identity_by_phone(&self, phone: &str) -> Result<Option<IdentityProfile>> {
        let row = sqlx::query("SELECT profile_json FROM identities WHERE phone = $1")
            .bind(phone.trim())
            .fetch_optional(&self.pool)
            .await?;
        match row {
            Some(r) => {
                let v: serde_json::Value = r.get("profile_json");
                Ok(Some(serde_json::from_value(v)?))
            }
            None => Ok(None),
        }
    }

    async fn list_identities(&self) -> Result<Vec<IdentityProfile>> {
        let rows = sqlx::query("SELECT profile_json FROM identities ORDER BY kind ASC, aid ASC")
            .fetch_all(&self.pool)
            .await?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let v: serde_json::Value = r.get("profile_json");
            out.push(serde_json::from_value(v)?);
        }
        Ok(out)
    }

    async fn delete_identity(&self, aid: &str) -> Result<bool> {
        let res = sqlx::query("DELETE FROM identities WHERE aid = $1")
            .bind(aid.to_ascii_lowercase())
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }

    async fn create_chat(&self, chat: &Chat) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        let ct = match chat.chat_type {
            ChatType::Dm => "dm",
            ChatType::Group => "group",
        };
        let guardrails = serde_json::to_value(&chat.guardrails)?;
        sqlx::query(
            "INSERT INTO chats (id, chat_type, title, pinned_context, guardrails_json, paused, latest_seq, created_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        )
        .bind(&chat.id)
        .bind(ct)
        .bind(&chat.title)
        .bind(&chat.pinned_context)
        .bind(guardrails)
        .bind(chat.paused)
        .bind(chat.latest_seq as i64)
        .bind(chat.created_at)
        .execute(&mut *tx)
        .await?;

        for m in &chat.members {
            let role = match m.role {
                ChatRole::Owner => "owner",
                ChatRole::Admin => "admin",
                ChatRole::Member => "member",
                ChatRole::Observer => "observer",
            };
            sqlx::query(
                "INSERT INTO chat_members (chat_id, aid, role, muted, joined_at)
                 VALUES ($1, $2, $3, $4, $5)
                 ON CONFLICT (chat_id, aid) DO UPDATE SET role = EXCLUDED.role, muted = EXCLUDED.muted",
            )
            .bind(&chat.id)
            .bind(&m.aid)
            .bind(role)
            .bind(m.muted)
            .bind(m.joined_at)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn get_chat(&self, chat_id: &str) -> Result<Option<Chat>> {
        let row = sqlx::query(
            "SELECT id, chat_type, title, pinned_context, guardrails_json, paused, latest_seq, created_at FROM chats WHERE id = $1",
        )
        .bind(chat_id)
        .fetch_optional(&self.pool)
        .await?;
        let Some(r) = row else {
            return Ok(None);
        };
        let ct: String = r.get("chat_type");
        let gval: serde_json::Value = r.get("guardrails_json");
        let latest_seq: i64 = r.get("latest_seq");
        let members = self.load_members(chat_id).await?;
        Ok(Some(Chat {
            id: r.get("id"),
            chat_type: if ct == "dm" { ChatType::Dm } else { ChatType::Group },
            title: r.get("title"),
            pinned_context: r.get("pinned_context"),
            guardrails: serde_json::from_value(gval).unwrap_or_default(),
            paused: r.get("paused"),
            created_at: r.get("created_at"),
            latest_seq: latest_seq.max(0) as u64,
            members,
        }))
    }

    async fn list_chats(&self) -> Result<Vec<Chat>> {
        let rows = sqlx::query("SELECT id FROM chats ORDER BY created_at DESC")
            .fetch_all(&self.pool)
            .await?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let id: String = r.get("id");
            if let Some(c) = self.get_chat(&id).await? {
                out.push(c);
            }
        }
        Ok(out)
    }

    async fn update_chat_settings(
        &self,
        chat_id: &str,
        title: Option<&str>,
        pinned_context: Option<Option<&str>>,
        guardrails: Option<&ChatGuardrails>,
    ) -> Result<Option<Chat>> {
        if let Some(t) = title {
            sqlx::query("UPDATE chats SET title = $1 WHERE id = $2")
                .bind(t)
                .bind(chat_id)
                .execute(&self.pool)
                .await?;
        }
        if let Some(pc) = pinned_context {
            sqlx::query("UPDATE chats SET pinned_context = $1 WHERE id = $2")
                .bind(pc)
                .bind(chat_id)
                .execute(&self.pool)
                .await?;
        }
        if let Some(g) = guardrails {
            sqlx::query("UPDATE chats SET guardrails_json = $1 WHERE id = $2")
                .bind(serde_json::to_value(g)?)
                .bind(chat_id)
                .execute(&self.pool)
                .await?;
        }
        self.get_chat(chat_id).await
    }

    async fn set_chat_paused(&self, chat_id: &str, paused: bool) -> Result<Option<Chat>> {
        sqlx::query("UPDATE chats SET paused = $1 WHERE id = $2")
            .bind(paused)
            .bind(chat_id)
            .execute(&self.pool)
            .await?;
        self.get_chat(chat_id).await
    }

    async fn add_chat_member(&self, m: &ChatMember) -> Result<()> {
        let role = match m.role {
            ChatRole::Owner => "owner",
            ChatRole::Admin => "admin",
            ChatRole::Member => "member",
            ChatRole::Observer => "observer",
        };
        sqlx::query(
            "INSERT INTO chat_members (chat_id, aid, role, muted, joined_at)
             VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (chat_id, aid) DO UPDATE SET role = EXCLUDED.role, muted = EXCLUDED.muted",
        )
        .bind(&m.chat_id)
        .bind(&m.aid)
        .bind(role)
        .bind(m.muted)
        .bind(m.joined_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn remove_chat_member(&self, chat_id: &str, aid: &str) -> Result<bool> {
        let res = sqlx::query("DELETE FROM chat_members WHERE chat_id = $1 AND aid = $2")
            .bind(chat_id)
            .bind(aid.to_ascii_lowercase())
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }

    async fn append_envelope(
        &self,
        envelope: &AzpEnvelope,
        hub_domain: &str,
        received_ts: i64,
    ) -> Result<(u64, bool)> {
        let mut tx = self.pool.begin().await?;
        if let Some(existing) = sqlx::query("SELECT hub_seq FROM envelopes WHERE id = $1")
            .bind(&envelope.id)
            .fetch_optional(&mut *tx)
            .await?
        {
            let seq: i64 = existing.get("hub_seq");
            tx.commit().await?;
            return Ok((seq as u64, true));
        }

        let seq_row = sqlx::query(
            "UPDATE chats SET latest_seq = latest_seq + 1 WHERE id = $1 RETURNING latest_seq",
        )
        .bind(&envelope.to.chat_id)
        .fetch_one(&mut *tx)
        .await?;
        let new_seq: i64 = seq_row.get("latest_seq");

        let mut persisted = envelope.clone();
        persisted.hub_meta = Some(HubMeta {
            hub_domain: hub_domain.to_string(),
            hub_seq: new_seq as u64,
            received_ts,
        });

        let event_type = serde_json::to_string(&persisted.event_type)?
            .trim_matches('"')
            .to_string();
        let cost_usd = persisted.meta.as_ref().and_then(|m| m.cost_usd).unwrap_or(0.0);
        let text_body = persisted.text_summary();
        let envelope_json = serde_json::to_value(&persisted)?;

        sqlx::query(
            "INSERT INTO envelopes (id, chat_id, hub_seq, ts, received_ts, event_type, sender_aid, trace_id, hop_count, cost_usd, envelope_json, text_body)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)",
        )
        .bind(&persisted.id)
        .bind(&persisted.to.chat_id)
        .bind(new_seq)
        .bind(persisted.ts)
        .bind(received_ts)
        .bind(event_type)
        .bind(persisted.from.aid.as_str())
        .bind(&persisted.routing.trace_id)
        .bind(persisted.routing.hop_count as i32)
        .bind(cost_usd)
        .bind(envelope_json)
        .bind(text_body)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok((new_seq as u64, false))
    }

    async fn get_envelope(&self, envelope_id: &str) -> Result<Option<AzpEnvelope>> {
        let row = sqlx::query("SELECT envelope_json FROM envelopes WHERE id = $1")
            .bind(envelope_id)
            .fetch_optional(&self.pool)
            .await?;
        match row {
            Some(r) => {
                let v: serde_json::Value = r.get("envelope_json");
                Ok(Some(serde_json::from_value(v)?))
            }
            None => Ok(None),
        }
    }

    async fn sync_chat(
        &self,
        chat_id: &str,
        since_seq: u64,
        limit: u32,
    ) -> Result<(Vec<AzpEnvelope>, u64)> {
        let latest: i64 = sqlx::query("SELECT latest_seq FROM chats WHERE id = $1")
            .bind(chat_id)
            .fetch_optional(&self.pool)
            .await?
            .map(|r| r.get("latest_seq"))
            .unwrap_or(0);

        let rows = sqlx::query(
            "SELECT envelope_json FROM envelopes WHERE chat_id = $1 AND hub_seq > $2 ORDER BY hub_seq ASC LIMIT $3",
        )
        .bind(chat_id)
        .bind(since_seq as i64)
        .bind(limit.clamp(1, 500) as i64)
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let v: serde_json::Value = r.get("envelope_json");
            out.push(serde_json::from_value(v)?);
        }
        Ok((out, latest.max(0) as u64))
    }

    async fn recent_envelopes(&self, chat_id: &str, limit: u32) -> Result<Vec<AzpEnvelope>> {
        let rows = sqlx::query(
            "SELECT envelope_json FROM envelopes WHERE chat_id = $1 ORDER BY hub_seq DESC LIMIT $2",
        )
        .bind(chat_id)
        .bind(limit.clamp(1, 200) as i64)
        .fetch_all(&self.pool)
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let v: serde_json::Value = r.get("envelope_json");
            out.push(serde_json::from_value(v)?);
        }
        out.reverse();
        Ok(out)
    }

    async fn search_messages(&self, query: &str, limit: u32) -> Result<Vec<AzpEnvelope>> {
        let q = query.trim();
        if q.is_empty() {
            return Ok(Vec::new());
        }
        let rows = sqlx::query(
            "SELECT envelope_json FROM envelopes
             WHERE to_tsvector('simple', text_body) @@ plainto_tsquery('simple', $1)
             ORDER BY ts DESC LIMIT $2",
        )
        .bind(q)
        .bind(limit.clamp(1, 100) as i64)
        .fetch_all(&self.pool)
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let v: serde_json::Value = r.get("envelope_json");
            out.push(serde_json::from_value(v)?);
        }
        Ok(out)
    }

    async fn trace_cost_usd(&self, trace_id: &str) -> Result<f64> {
        let row = sqlx::query(
            "SELECT COALESCE(SUM(cost_usd), 0.0) AS total FROM envelopes WHERE trace_id = $1",
        )
        .bind(trace_id)
        .fetch_one(&self.pool)
        .await?;
        Ok(row.get("total"))
    }

    async fn record_receipt(&self, message_id: &str, aid: &str, status: &str, ts: i64) -> Result<()> {
        sqlx::query(
            "INSERT INTO receipts (message_id, aid, status, ts)
             VALUES ($1, $2, $3, $4)
             ON CONFLICT (message_id, aid) DO UPDATE SET status = EXCLUDED.status, ts = EXCLUDED.ts",
        )
        .bind(message_id)
        .bind(aid.to_ascii_lowercase())
        .bind(status)
        .bind(ts)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn create_approval(&self, r: &ApprovalRecord) -> Result<()> {
        let risk = match r.risk {
            ApprovalRisk::Low => "low",
            ApprovalRisk::Medium => "medium",
            ApprovalRisk::High => "high",
        };
        sqlx::query(
            "INSERT INTO approvals (approval_id, chat_id, message_id, requester_aid, action, summary, risk, command, workspace, status, decided_by, comment, created_at, decided_at)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14)
             ON CONFLICT (approval_id) DO UPDATE SET status = EXCLUDED.status",
        )
        .bind(&r.approval_id)
        .bind(&r.chat_id)
        .bind(&r.message_id)
        .bind(&r.requester_aid)
        .bind(&r.action)
        .bind(&r.summary)
        .bind(risk)
        .bind(&r.command)
        .bind(&r.workspace)
        .bind(r.status.as_str())
        .bind(&r.decided_by)
        .bind(&r.comment)
        .bind(r.created_at)
        .bind(r.decided_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn get_approval(&self, approval_id: &str) -> Result<Option<ApprovalRecord>> {
        let row = sqlx::query("SELECT * FROM approvals WHERE approval_id = $1")
            .bind(approval_id)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row.as_ref().map(map_approval_row))
    }

    async fn list_approvals(
        &self,
        chat_id: Option<&str>,
        status: Option<ApprovalStatus>,
    ) -> Result<Vec<ApprovalRecord>> {
        let rows = match (chat_id, status) {
            (Some(cid), Some(st)) => {
                sqlx::query("SELECT * FROM approvals WHERE chat_id = $1 AND status = $2 ORDER BY created_at DESC")
                    .bind(cid)
                    .bind(st.as_str())
                    .fetch_all(&self.pool)
                    .await?
            }
            (Some(cid), None) => {
                sqlx::query("SELECT * FROM approvals WHERE chat_id = $1 ORDER BY created_at DESC")
                    .bind(cid)
                    .fetch_all(&self.pool)
                    .await?
            }
            (None, Some(st)) => {
                sqlx::query("SELECT * FROM approvals WHERE status = $1 ORDER BY created_at DESC")
                    .bind(st.as_str())
                    .fetch_all(&self.pool)
                    .await?
            }
            (None, None) => {
                sqlx::query("SELECT * FROM approvals ORDER BY created_at DESC")
                    .fetch_all(&self.pool)
                    .await?
            }
        };
        Ok(rows.iter().map(map_approval_row).collect())
    }

    async fn resolve_approval(
        &self,
        approval_id: &str,
        status: ApprovalStatus,
        decided_by: &str,
        comment: Option<&str>,
        decided_at: i64,
    ) -> Result<Option<ApprovalRecord>> {
        sqlx::query(
            "UPDATE approvals SET status = $1, decided_by = $2, comment = $3, decided_at = $4 WHERE approval_id = $5",
        )
        .bind(status.as_str())
        .bind(decided_by)
        .bind(comment)
        .bind(decided_at)
        .bind(approval_id)
        .execute(&self.pool)
        .await?;
        self.get_approval(approval_id).await
    }

    async fn get_agent_session(&self, aid: &str, chat_id: &str) -> Result<Option<String>> {
        let row = sqlx::query(
            "SELECT external_session_id FROM agent_sessions WHERE aid = $1 AND chat_id = $2",
        )
        .bind(aid.to_ascii_lowercase())
        .bind(chat_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|r| r.get("external_session_id")))
    }

    async fn upsert_agent_session(
        &self,
        aid: &str,
        chat_id: &str,
        external_session_id: &str,
        updated_at: i64,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO agent_sessions (aid, chat_id, external_session_id, updated_at)
             VALUES ($1, $2, $3, $4)
             ON CONFLICT (aid, chat_id) DO UPDATE SET external_session_id = EXCLUDED.external_session_id, updated_at = EXCLUDED.updated_at",
        )
        .bind(aid.to_ascii_lowercase())
        .bind(chat_id)
        .bind(external_session_id)
        .bind(updated_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn put_blob_meta(&self, m: &BlobMeta) -> Result<()> {
        sqlx::query(
            "INSERT INTO blobs (blob_id, sha256, filename, mime_type, size_bytes, created_at)
             VALUES ($1,$2,$3,$4,$5,$6)
             ON CONFLICT (blob_id) DO NOTHING",
        )
        .bind(&m.blob_id)
        .bind(&m.sha256)
        .bind(&m.filename)
        .bind(&m.mime_type)
        .bind(m.size_bytes as i64)
        .bind(m.created_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn get_blob_meta(&self, blob_id: &str) -> Result<Option<BlobMeta>> {
        let row = sqlx::query("SELECT * FROM blobs WHERE blob_id = $1")
            .bind(blob_id)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row.map(|r| BlobMeta {
            blob_id: r.get("blob_id"),
            sha256: r.get("sha256"),
            filename: r.get("filename"),
            mime_type: r.get("mime_type"),
            size_bytes: r.get::<i64, _>("size_bytes").max(0) as u64,
            created_at: r.get("created_at"),
        }))
    }
}
