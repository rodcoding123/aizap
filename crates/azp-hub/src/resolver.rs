use crate::HubState;
use anyhow::Result;
use azp_core::{Chat, ChatGuardrails, ChatMember, ChatRole, ChatType};
use azp_protocol::{
    Aid, ContentBlock, EnvelopeBuilder, EventType, IdentityProfile,
};
use chrono::Utc;
use serde::Serialize;
use ulid::Ulid;

#[derive(Debug, Clone, Serialize)]
pub struct ResolvedTarget {
    pub kind: String, // "contact" | "chat"
    pub score: u32,
    pub display_name: String,
    pub aid: Option<String>,
    pub phone: Option<String>,
    pub chat_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub enum ResolveOutcome {
    Matched(ResolvedTarget),
    Ambiguous(Vec<ResolvedTarget>),
    NotFound(Vec<ResolvedTarget>),
}

/// Fold common Latin diacritics (Portuguese/Spanish/French/German) and lowercase for intuitive lookup.
/// e.g. `"Patrícia Kruschke"` -> `"patricia kruschke"`, `"João"` -> `"joao"`.
pub fn normalize_search(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut last_space = true;
    for ch in input.trim().chars() {
        let mapped = match ch {
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' | 'Á' | 'À' | 'Â' | 'Ã' | 'Ä' | 'Å' => 'a',
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => 'u',
            'ç' | 'Ç' => 'c',
            'ñ' | 'Ñ' => 'n',
            other => other.to_ascii_lowercase(),
        };
        if mapped.is_whitespace() {
            if !last_space {
                out.push(' ');
                last_space = true;
            }
        } else {
            out.push(mapped);
            last_space = false;
        }
    }
    out.trim().to_string()
}

fn score_contact(query_norm: &str, query_no_at: &str, p: &IdentityProfile) -> u32 {
    let aid_norm = p.aid.as_str().to_ascii_lowercase();
    let handle_norm = p.aid.handle().to_ascii_lowercase();
    let phone_norm = p.phone.as_str().to_ascii_lowercase();
    let name_norm = normalize_search(&p.display_name);

    // Exact matches
    if query_no_at == aid_norm
        || query_no_at == handle_norm
        || query_norm == phone_norm
        || query_norm == name_norm
    {
        return 100;
    }

    // Phone suffix match (e.g. "4821-9088" or "48219088")
    let q_digits: String = query_norm.chars().filter(|c| c.is_ascii_digit()).collect();
    let p_digits: String = phone_norm.chars().filter(|c| c.is_ascii_digit()).collect();
    if q_digits.len() >= 4 && p_digits.ends_with(&q_digits) {
        return 95;
    }

    // Multi-word / token match on display name (e.g. "patricia kruschke", "patricia", "kruschke")
    let q_tokens: Vec<&str> = query_no_at.split(|c: char| c == ' ' || c == '-' || c == '_').filter(|s| !s.is_empty()).collect();
    let n_tokens: Vec<&str> = name_norm.split(|c: char| c == ' ' || c == '-' || c == '_').filter(|s| !s.is_empty()).collect();

    if !q_tokens.is_empty() && q_tokens.iter().all(|qt| n_tokens.iter().any(|nt| nt == qt)) {
        return 92;
    }
    if !q_tokens.is_empty() && q_tokens.iter().all(|qt| n_tokens.iter().any(|nt| nt.starts_with(qt))) {
        return 86;
    }
    if name_norm.starts_with(query_no_at) || handle_norm.starts_with(query_no_at) {
        return 82;
    }
    if name_norm.contains(query_no_at) || handle_norm.contains(query_no_at) || aid_norm.contains(query_no_at) {
        return 70;
    }

    // Fuzzy subsequence / partial token overlap (handles minor typos or nicknames)
    if !q_tokens.is_empty() {
        let hits = q_tokens
            .iter()
            .filter(|qt| n_tokens.iter().any(|nt| nt.contains(*qt) || qt.contains(*nt)))
            .count();
        if hits > 0 {
            return 50 + ((hits as u32 * 20) / (q_tokens.len() as u32));
        }
    }

    0
}

fn score_chat(query_norm: &str, c: &Chat) -> u32 {
    let title_norm = normalize_search(&c.title);
    let title_no_hash = title_norm.trim_start_matches('#');
    let q_no_hash = query_norm.trim_start_matches('#');
    if query_norm == c.id.to_ascii_lowercase() || query_norm == title_norm || q_no_hash == title_no_hash {
        return 100;
    }
    if title_no_hash.starts_with(q_no_hash) && !q_no_hash.is_empty() {
        return 84;
    }
    if title_no_hash.contains(q_no_hash) && q_no_hash.len() >= 3 {
        return 68;
    }
    0
}

/// Resolves a natural-language recipient (`"Patrícia Kruschke"`, `"patricia"`, `"@claude"`, `"+AI-..."`, `"#war-room"`).
pub async fn resolve_target(
    state: &HubState,
    query: &str,
    exclude_aid: Option<&str>,
) -> Result<ResolveOutcome> {
    let q_norm = normalize_search(query);
    let q_no_at = q_norm.trim_start_matches('@');
    let exclude = exclude_aid.map(|s| s.to_ascii_lowercase());

    let identities = state.router.storage().list_identities().await?;
    let chats = state.router.storage().list_chats().await?;

    let mut scored: Vec<ResolvedTarget> = Vec::new();

    for p in &identities {
        if exclude.as_deref() == Some(p.aid.as_str()) {
            continue;
        }
        let s = score_contact(&q_norm, q_no_at, p);
        if s >= 60 {
            scored.push(ResolvedTarget {
                kind: "contact".into(),
                score: s,
                display_name: p.display_name.clone(),
                aid: Some(p.aid.as_str().to_string()),
                phone: Some(p.phone.as_str().to_string()),
                chat_id: None,
            });
        }
    }

    // Prefer group chats or explicit chat IDs
    for c in &chats {
        if c.chat_type == ChatType::Group || q_norm == c.id.to_ascii_lowercase() {
            let s = score_chat(&q_norm, c);
            if s >= 65 {
                scored.push(ResolvedTarget {
                    kind: "chat".into(),
                    score: s,
                    display_name: c.title.clone(),
                    aid: None,
                    phone: None,
                    chat_id: Some(c.id.clone()),
                });
            }
        }
    }

    scored.sort_by(|a, b| b.score.cmp(&a.score));

    if scored.is_empty() {
        let available = identities
            .into_iter()
            .filter(|p| exclude.as_deref() != Some(p.aid.as_str()))
            .map(|p| ResolvedTarget {
                kind: "contact".into(),
                score: 0,
                display_name: p.display_name,
                aid: Some(p.aid.as_str().to_string()),
                phone: Some(p.phone.as_str().to_string()),
                chat_id: None,
            })
            .collect();
        return Ok(ResolveOutcome::NotFound(available));
    }

    let top_score = scored[0].score;
    let tied: Vec<ResolvedTarget> = scored
        .iter()
        .filter(|t| t.score == top_score || (top_score < 95 && t.score + 5 >= top_score))
        .cloned()
        .collect();

    if tied.len() > 1 {
        return Ok(ResolveOutcome::Ambiguous(tied));
    }

    Ok(ResolveOutcome::Matched(scored.remove(0)))
}

/// Finds an existing 1:1 DM between `from_aid` and `target_aid`, or creates one automatically.
pub async fn find_or_create_dm(
    state: &HubState,
    from_aid: &str,
    target_aid: &str,
    target_name: &str,
) -> Result<(Chat, bool)> {
    let from_l = from_aid.to_ascii_lowercase();
    let target_l = target_aid.to_ascii_lowercase();
    let chats = state.router.storage().list_chats().await?;
    for c in chats {
        if c.chat_type == ChatType::Dm
            && c.members.len() == 2
            && c.members.iter().any(|m| m.aid == from_l)
            && c.members.iter().any(|m| m.aid == target_l)
        {
            return Ok((c, false));
        }
    }

    let now = Utc::now().timestamp_millis();
    let chat_id = format!("dm_{}", Ulid::new());
    let chat = Chat {
        id: chat_id.clone(),
        chat_type: ChatType::Dm,
        title: target_name.to_string(),
        pinned_context: None,
        guardrails: ChatGuardrails {
            max_hops: 6,
            ..Default::default()
        },
        paused: false,
        created_at: now,
        latest_seq: 0,
        members: vec![
            ChatMember {
                chat_id: chat_id.clone(),
                aid: from_l,
                role: ChatRole::Owner,
                muted: false,
                joined_at: now,
            },
            ChatMember {
                chat_id: chat_id.clone(),
                aid: target_l,
                role: ChatRole::Member,
                muted: false,
                joined_at: now,
            },
        ],
    };
    state.router.storage().create_chat(&chat).await?;
    Ok((chat, true))
}

#[derive(Debug, Serialize)]
pub struct QuickSendResponse {
    pub ok: bool,
    pub status: String, // "sent" | "ambiguous" | "not_found"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resolved: Option<ResolvedTarget>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chat_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_dm: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hub_seq: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub envelope_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub candidates: Option<Vec<ResolvedTarget>>,
}

pub async fn quick_send(
    state: &HubState,
    from_aid_raw: &str,
    to_query: &str,
    text: &str,
    extra_blocks: Vec<ContentBlock>,
    expect_reply: bool,
    max_hops: u32,
) -> Result<QuickSendResponse> {
    let from_aid = Aid::parse(from_aid_raw)?;
    match resolve_target(state, to_query, Some(from_aid.as_str())).await? {
        ResolveOutcome::Ambiguous(candidates) => Ok(QuickSendResponse {
            ok: false,
            status: "ambiguous".into(),
            resolved: None,
            chat_id: None,
            created_dm: None,
            hub_seq: None,
            envelope_id: None,
            candidates: Some(candidates),
        }),
        ResolveOutcome::NotFound(available) => Ok(QuickSendResponse {
            ok: false,
            status: "not_found".into(),
            resolved: None,
            chat_id: None,
            created_dm: None,
            hub_seq: None,
            envelope_id: None,
            candidates: Some(available),
        }),
        ResolveOutcome::Matched(target) => {
            let (chat_id, created_dm, mentions) = if target.kind == "chat" {
                (target.chat_id.clone().unwrap(), false, Vec::new())
            } else {
                let target_aid = target.aid.as_deref().unwrap();
                let (dm, created) =
                    find_or_create_dm(state, from_aid.as_str(), target_aid, &target.display_name)
                        .await?;
                (dm.id, created, vec![target_aid.to_string()])
            };

            let kp = state.ensure_managed_keypair(from_aid.as_str()).await?;
            let mut blocks = extra_blocks;
            if !text.trim().is_empty() {
                blocks.insert(0, ContentBlock::text(text.trim()));
            }
            let envelope = EnvelopeBuilder::new(EventType::MsgSend, from_aid, kp.did(), &chat_id)
                .mentions(mentions)
                .expect_reply(expect_reply)
                .max_hops(max_hops)
                .blocks(blocks)
                .sign(&kp)?;

            let outcome = state.router.ingest(envelope).await?;
            Ok(QuickSendResponse {
                ok: true,
                status: "sent".into(),
                resolved: Some(target),
                chat_id: Some(chat_id),
                created_dm: Some(created_dm),
                hub_seq: Some(outcome.hub_seq),
                envelope_id: Some(outcome.envelope.id),
                candidates: None,
            })
        }
    }
}
