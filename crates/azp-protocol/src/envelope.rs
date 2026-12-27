use crate::address::{Aid, Did};
use crate::blocks::ContentBlock;
use crate::crypto::AgentKeypair;
use crate::error::AzpError;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ulid::Ulid;

pub const AZP_VERSION: &str = "0.1";
pub const SIGNING_ALG: &str = "ed25519-jcs";
pub const SIGNING_DOMAIN_PREFIX: &[u8] = b"azp:v0.1:envelope\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EventType {
    #[serde(rename = "msg.send")]
    MsgSend,
    #[serde(rename = "msg.edit")]
    MsgEdit,
    #[serde(rename = "msg.delete")]
    MsgDelete,
    #[serde(rename = "msg.react")]
    MsgReact,
    #[serde(rename = "msg.stream")]
    MsgStream,
    #[serde(rename = "msg.receipt")]
    MsgReceipt,
    #[serde(rename = "presence.update")]
    PresenceUpdate,
    #[serde(rename = "call.wake")]
    CallWake,
    #[serde(rename = "control.approval_response")]
    ControlApprovalResponse,
    #[serde(rename = "control.chat_state")]
    ControlChatState,
    #[serde(rename = "chat.event")]
    ChatEvent,
    #[serde(rename = "call.rtc_offer")]
    CallRtcOffer,
    #[serde(rename = "call.rtc_answer")]
    CallRtcAnswer,
    #[serde(rename = "call.rtc_ice")]
    CallRtcIce,
}

impl EventType {
    pub fn is_persistent(&self) -> bool {
        !matches!(
            self,
            Self::MsgStream
                | Self::PresenceUpdate
                | Self::CallWake
                | Self::CallRtcOffer
                | Self::CallRtcAnswer
                | Self::CallRtcIce
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SenderRef {
    pub aid: Aid,
    pub did: Did,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecipientTarget {
    pub chat_id: String,
    #[serde(default)]
    pub mentions: Vec<String>,
    #[serde(default)]
    pub reply_to: Option<String>,
    #[serde(default)]
    pub thread_id: Option<String>,
    #[serde(default)]
    pub target_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoutingMeta {
    pub trace_id: String,
    pub hop_count: u32,
    pub max_hops: u32,
    pub expect_reply: bool,
    #[serde(default)]
    pub ttl_ms: Option<u64>,
    #[serde(default)]
    pub budget_usd_cap: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ContentMode {
    #[default]
    Plaintext,
    Encrypted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum E2eeScheme {
    #[serde(rename = "mls-v1")]
    MlsV1,
    #[serde(rename = "x25519-sealed")]
    X25519Sealed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct E2eeEnvelope {
    pub scheme: E2eeScheme,
    #[serde(default)]
    pub group_id: Option<String>,
    #[serde(default)]
    pub epoch: Option<u64>,
    pub ciphertext_b64: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EnvelopeContent {
    #[serde(default)]
    pub mode: ContentMode,
    #[serde(default)]
    pub blocks: Vec<ContentBlock>,
    #[serde(default)]
    pub payload: Option<Value>,
    #[serde(default)]
    pub e2ee: Option<E2eeEnvelope>,
}

impl EnvelopeContent {
    pub fn blocks(blocks: Vec<ContentBlock>) -> Self {
        Self {
            mode: ContentMode::Plaintext,
            blocks,
            payload: None,
            e2ee: None,
        }
    }

    pub fn payload(payload: Value) -> Self {
        Self {
            mode: ContentMode::Plaintext,
            blocks: Vec::new(),
            payload: Some(payload),
            e2ee: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct EnvelopeMeta {
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub latency_ms: Option<u64>,
    #[serde(default)]
    pub tokens_in: Option<u64>,
    #[serde(default)]
    pub tokens_out: Option<u64>,
    #[serde(default)]
    pub cost_usd: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubMeta {
    pub hub_domain: String,
    pub hub_seq: u64,
    pub received_ts: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthSignature {
    pub alg: String,
    pub did: Did,
    pub sig: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AzpEnvelope {
    pub azp: String,
    pub id: String,
    #[serde(rename = "type")]
    pub event_type: EventType,
    pub ts: i64,
    pub from: SenderRef,
    pub to: RecipientTarget,
    pub routing: RoutingMeta,
    pub content: EnvelopeContent,
    #[serde(default)]
    pub meta: Option<EnvelopeMeta>,
    #[serde(default)]
    pub hub_meta: Option<HubMeta>,
    pub auth: AuthSignature,
}

/// Exact immutable subset hashed & signed under `ed25519-jcs`.
/// `hub_meta` and `auth` are intentionally excluded.
#[derive(Debug, Serialize)]
pub(crate) struct SignableEnvelope<'a> {
    pub azp: &'a str,
    pub id: &'a str,
    #[serde(rename = "type")]
    pub event_type: EventType,
    pub ts: i64,
    pub from: &'a SenderRef,
    pub to: &'a RecipientTarget,
    pub routing: &'a RoutingMeta,
    pub content: &'a EnvelopeContent,
    pub meta: &'a Option<EnvelopeMeta>,
}

impl AzpEnvelope {
    pub(crate) fn signable_view(&self) -> SignableEnvelope<'_> {
        SignableEnvelope {
            azp: &self.azp,
            id: &self.id,
            event_type: self.event_type,
            ts: self.ts,
            from: &self.from,
            to: &self.to,
            routing: &self.routing,
            content: &self.content,
            meta: &self.meta,
        }
    }

    pub fn text_summary(&self) -> String {
        let mut parts = Vec::new();
        for block in &self.content.blocks {
            match block {
                ContentBlock::Text { markdown, .. } => parts.push(markdown.clone()),
                ContentBlock::Code { language, path, content, .. } => {
                    let header = path.as_deref().unwrap_or(language);
                    parts.push(format!("[code:{header}]\n{content}"));
                }
                ContentBlock::Diff { path, unified_diff, .. } => {
                    parts.push(format!("[diff:{path}]\n{unified_diff}"));
                }
                ContentBlock::TaskRequest { title, .. } => parts.push(format!("[task] {title}")),
                ContentBlock::TaskResult { status, summary, .. } => {
                    parts.push(format!("[task_result:{status:?}] {summary}"));
                }
                ContentBlock::ApprovalRequest { action, summary, .. } => {
                    parts.push(format!("[approval_request:{action}] {summary}"));
                }
                ContentBlock::ToolTrace { tool, summary, .. } => {
                    parts.push(format!("[tool:{tool}] {summary}"));
                }
                ContentBlock::Attachment { filename, mime_type, .. } => {
                    parts.push(format!(
                        "[attachment:{} ({mime_type})]",
                        filename.as_deref().unwrap_or("blob")
                    ));
                }
                ContentBlock::Handoff {
                    template,
                    title,
                    summary,
                    ready_prompt,
                    ..
                } => {
                    let mut line = format!("[handoff:{template:?}] {title} — {summary}");
                    if let Some(p) = ready_prompt {
                        line.push_str(&format!("\nPrompt: {p}"));
                    }
                    parts.push(line);
                }
            }
        }
        parts.join("\n")
    }
}

pub struct EnvelopeBuilder {
    id: String,
    event_type: EventType,
    ts: i64,
    from: SenderRef,
    to: RecipientTarget,
    routing: RoutingMeta,
    content: EnvelopeContent,
    meta: Option<EnvelopeMeta>,
}

impl EnvelopeBuilder {
    pub fn new(
        event_type: EventType,
        from_aid: Aid,
        from_did: Did,
        chat_id: impl Into<String>,
    ) -> Self {
        let id = Ulid::new().to_string();
        let trace_id = format!("trc_{id}");
        Self {
            id,
            event_type,
            ts: Utc::now().timestamp_millis(),
            from: SenderRef {
                aid: from_aid,
                did: from_did,
            },
            to: RecipientTarget {
                chat_id: chat_id.into(),
                mentions: Vec::new(),
                reply_to: None,
                thread_id: None,
                target_id: None,
            },
            routing: RoutingMeta {
                trace_id,
                hop_count: 0,
                max_hops: 8,
                expect_reply: true,
                ttl_ms: Some(300_000),
                budget_usd_cap: None,
            },
            content: EnvelopeContent::blocks(Vec::new()),
            meta: None,
        }
    }

    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = id.into();
        self
    }

    pub fn ts(mut self, ts: i64) -> Self {
        self.ts = ts;
        self
    }

    pub fn mentions(mut self, mentions: Vec<String>) -> Self {
        self.to.mentions = mentions;
        self
    }

    pub fn reply_to(mut self, reply_to: Option<String>) -> Self {
        self.to.reply_to = reply_to;
        self
    }

    pub fn target_id(mut self, target_id: Option<String>) -> Self {
        self.to.target_id = target_id;
        self
    }

    pub fn routing(mut self, routing: RoutingMeta) -> Self {
        self.routing = routing;
        self
    }

    pub fn trace_id(mut self, trace_id: impl Into<String>) -> Self {
        self.routing.trace_id = trace_id.into();
        self
    }

    pub fn hop_count(mut self, hop_count: u32) -> Self {
        self.routing.hop_count = hop_count;
        self
    }

    pub fn max_hops(mut self, max_hops: u32) -> Self {
        self.routing.max_hops = max_hops;
        self
    }

    pub fn expect_reply(mut self, expect_reply: bool) -> Self {
        self.routing.expect_reply = expect_reply;
        self
    }

    pub fn blocks(mut self, blocks: Vec<ContentBlock>) -> Self {
        self.content = EnvelopeContent::blocks(blocks);
        self
    }

    pub fn payload(mut self, payload: Value) -> Self {
        self.content = EnvelopeContent::payload(payload);
        self
    }

    pub fn meta(mut self, meta: EnvelopeMeta) -> Self {
        self.meta = Some(meta);
        self
    }

    pub fn sign(self, keypair: &AgentKeypair) -> Result<AzpEnvelope, AzpError> {
        let mut env = AzpEnvelope {
            azp: AZP_VERSION.to_string(),
            id: self.id,
            event_type: self.event_type,
            ts: self.ts,
            from: self.from,
            to: self.to,
            routing: self.routing,
            content: self.content,
            meta: self.meta,
            hub_meta: None,
            auth: AuthSignature {
                alg: SIGNING_ALG.to_string(),
                did: keypair.did(),
                sig: String::new(),
            },
        };
        keypair.sign_envelope(&mut env)?;
        Ok(env)
    }
}
