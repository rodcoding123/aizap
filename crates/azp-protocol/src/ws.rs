use crate::envelope::AzpEnvelope;
use crate::identity::{PresenceState, PresenceStatus};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "frame", rename_all = "snake_case")]
pub enum WsClientFrame {
    Hello {
        aid: String,
        #[serde(default)]
        did: Option<String>,
        #[serde(default)]
        presence: PresenceStatus,
        #[serde(default)]
        client_name: Option<String>,
    },
    Envelope {
        envelope: AzpEnvelope,
    },
    #[serde(rename = "sync.request")]
    SyncRequest {
        chat_id: String,
        since_seq: u64,
        #[serde(default = "default_sync_limit")]
        limit: u32,
    },
    Presence {
        status: PresenceStatus,
        #[serde(default)]
        activity: Option<String>,
    },
    Stream {
        chat_id: String,
        stream_id: String,
        delta: String,
        #[serde(default)]
        done: bool,
    },
    Ping {
        ts: i64,
    },
}

fn default_sync_limit() -> u32 {
    100
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "frame", rename_all = "snake_case")]
pub enum WsServerFrame {
    Welcome {
        hub_domain: String,
        aid: String,
        server_ts: i64,
    },
    Envelope {
        envelope: AzpEnvelope,
    },
    #[serde(rename = "sync.response")]
    SyncResponse {
        chat_id: String,
        envelopes: Vec<AzpEnvelope>,
        latest_seq: u64,
    },
    Wake {
        target_aid: String,
        chat_id: String,
        pinned_context: Option<String>,
        trigger_envelope: AzpEnvelope,
        recent_envelopes: Vec<AzpEnvelope>,
        next_hop_count: u32,
        max_hops: u32,
    },
    Presence {
        presence: PresenceState,
    },
    Stream {
        chat_id: String,
        from_aid: String,
        stream_id: String,
        delta: String,
        done: bool,
    },
    ChatUpdated {
        chat_id: String,
        paused: bool,
        max_hops: u32,
    },
    ApprovalUpdated {
        approval_id: String,
        chat_id: String,
        status: String,
        decided_by: Option<String>,
        comment: Option<String>,
    },
    AbortAgent {
        chat_id: String,
        target_aid: Option<String>,
        reason: String,
    },
    Error {
        code: String,
        message: String,
        #[serde(default)]
        ref_id: Option<String>,
    },
    Pong {
        ts: i64,
    },
}
