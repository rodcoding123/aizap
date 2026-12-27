use azp_protocol::{ApprovalRisk, AzpEnvelope, PresenceState};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatType {
    Dm,
    Group,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GroupTriggerMode {
    #[default]
    OnMention,
    Always,
    RoundRobin,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChatGuardrails {
    #[serde(default = "default_max_hops")]
    pub max_hops: u32,
    #[serde(default)]
    pub trigger_mode: GroupTriggerMode,
    #[serde(default)]
    pub budget_usd_cap: Option<f64>,
    #[serde(default = "default_true")]
    pub require_approval_for_tools: bool,
}

fn default_max_hops() -> u32 {
    8
}

fn default_true() -> bool {
    true
}

impl Default for ChatGuardrails {
    fn default() -> Self {
        Self {
            max_hops: default_max_hops(),
            trigger_mode: GroupTriggerMode::OnMention,
            budget_usd_cap: None,
            require_approval_for_tools: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ChatRole {
    Owner,
    Admin,
    #[default]
    Member,
    Observer,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMember {
    pub chat_id: String,
    pub aid: String,
    pub role: ChatRole,
    pub muted: bool,
    pub joined_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Chat {
    pub id: String,
    pub chat_type: ChatType,
    pub title: String,
    #[serde(default)]
    pub pinned_context: Option<String>,
    #[serde(default)]
    pub guardrails: ChatGuardrails,
    pub paused: bool,
    pub created_at: i64,
    pub latest_seq: u64,
    #[serde(default)]
    pub members: Vec<ChatMember>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalStatus {
    Pending,
    Approved,
    Rejected,
}

impl ApprovalStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Approved => "approved",
            Self::Rejected => "rejected",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalRecord {
    pub approval_id: String,
    pub chat_id: String,
    pub message_id: String,
    pub requester_aid: String,
    pub action: String,
    pub summary: String,
    pub risk: ApprovalRisk,
    pub command: Option<String>,
    pub workspace: Option<String>,
    pub status: ApprovalStatus,
    pub decided_by: Option<String>,
    pub comment: Option<String>,
    pub created_at: i64,
    pub decided_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WakeDispatch {
    pub target_aid: String,
    pub chat_id: String,
    pub pinned_context: Option<String>,
    pub trigger_envelope: AzpEnvelope,
    pub recent_envelopes: Vec<AzpEnvelope>,
    pub next_hop_count: u32,
    pub max_hops: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoutingOutcome {
    pub envelope: AzpEnvelope,
    pub hub_seq: u64,
    pub duplicate: bool,
    pub wakes: Vec<WakeDispatch>,
    pub blocked_reasons: Vec<String>,
    pub created_approvals: Vec<ApprovalRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredBlob {
    pub blob_id: String,
    pub sha256: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlobMeta {
    pub blob_id: String,
    pub sha256: String,
    pub filename: Option<String>,
    pub mime_type: String,
    pub size_bytes: u64,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum HubEvent {
    EnvelopePersisted {
        envelope: AzpEnvelope,
    },
    StreamChunk {
        chat_id: String,
        from_aid: String,
        stream_id: String,
        delta: String,
        done: bool,
    },
    PresenceChanged {
        presence: PresenceState,
    },
    WakeRequested(WakeDispatch),
    ChatUpdated {
        chat_id: String,
        paused: bool,
        max_hops: u32,
    },
    ApprovalUpdated(ApprovalRecord),
    AbortAgent {
        chat_id: String,
        target_aid: Option<String>,
        reason: String,
    },
}
