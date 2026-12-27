use crate::models::{
    ApprovalRecord, ApprovalStatus, BlobMeta, Chat, ChatGuardrails, ChatMember, HubEvent,
    StoredBlob,
};
use anyhow::Result;
use async_trait::async_trait;
use azp_protocol::{AzpEnvelope, IdentityProfile};
use tokio::sync::broadcast;

/// Portable persistence boundary.
/// Local-First uses SQLite WAL + FTS5; Cloud Scale uses PostgreSQL 17+ without changing router logic.
#[async_trait]
pub trait StoragePort: Send + Sync {
    async fn upsert_identity(&self, profile: &IdentityProfile) -> Result<()>;
    async fn get_identity_by_aid(&self, aid: &str) -> Result<Option<IdentityProfile>>;
    async fn get_identity_by_phone(&self, phone: &str) -> Result<Option<IdentityProfile>>;
    async fn list_identities(&self) -> Result<Vec<IdentityProfile>>;
    async fn delete_identity(&self, aid: &str) -> Result<bool>;

    async fn create_chat(&self, chat: &Chat) -> Result<()>;
    async fn get_chat(&self, chat_id: &str) -> Result<Option<Chat>>;
    async fn list_chats(&self) -> Result<Vec<Chat>>;
    async fn update_chat_settings(
        &self,
        chat_id: &str,
        title: Option<&str>,
        pinned_context: Option<Option<&str>>,
        guardrails: Option<&ChatGuardrails>,
    ) -> Result<Option<Chat>>;
    async fn set_chat_paused(&self, chat_id: &str, paused: bool) -> Result<Option<Chat>>;
    async fn add_chat_member(&self, member: &ChatMember) -> Result<()>;
    async fn remove_chat_member(&self, chat_id: &str, aid: &str) -> Result<bool>;

    /// Atomically persists an immutable envelope and assigns a monotonic `hub_seq` for `chat_id`.
    /// Returns `(hub_seq, is_duplicate)`.
    async fn append_envelope(
        &self,
        envelope: &AzpEnvelope,
        hub_domain: &str,
        received_ts: i64,
    ) -> Result<(u64, bool)>;
    async fn get_envelope(&self, envelope_id: &str) -> Result<Option<AzpEnvelope>>;
    async fn sync_chat(
        &self,
        chat_id: &str,
        since_seq: u64,
        limit: u32,
    ) -> Result<(Vec<AzpEnvelope>, u64)>;
    async fn recent_envelopes(&self, chat_id: &str, limit: u32) -> Result<Vec<AzpEnvelope>>;
    async fn search_messages(&self, query: &str, limit: u32) -> Result<Vec<AzpEnvelope>>;
    async fn trace_cost_usd(&self, trace_id: &str) -> Result<f64>;

    async fn record_receipt(
        &self,
        message_id: &str,
        aid: &str,
        status: &str,
        ts: i64,
    ) -> Result<()>;

    async fn create_approval(&self, record: &ApprovalRecord) -> Result<()>;
    async fn get_approval(&self, approval_id: &str) -> Result<Option<ApprovalRecord>>;
    async fn list_approvals(
        &self,
        chat_id: Option<&str>,
        status: Option<ApprovalStatus>,
    ) -> Result<Vec<ApprovalRecord>>;
    async fn resolve_approval(
        &self,
        approval_id: &str,
        status: ApprovalStatus,
        decided_by: &str,
        comment: Option<&str>,
        decided_at: i64,
    ) -> Result<Option<ApprovalRecord>>;

    async fn get_agent_session(&self, aid: &str, chat_id: &str) -> Result<Option<String>>;
    async fn upsert_agent_session(
        &self,
        aid: &str,
        chat_id: &str,
        external_session_id: &str,
        updated_at: i64,
    ) -> Result<()>;

    async fn put_blob_meta(&self, meta: &BlobMeta) -> Result<()>;
    async fn get_blob_meta(&self, blob_id: &str) -> Result<Option<BlobMeta>>;
}

/// Portable realtime fan-out boundary.
/// Local-First uses Tokio Broadcast; Cloud Cluster uses NATS JetStream.
#[async_trait]
pub trait EventBusPort: Send + Sync {
    async fn publish(&self, event: HubEvent) -> Result<()>;
    fn subscribe(&self) -> broadcast::Receiver<HubEvent>;
}

/// Portable binary attachment boundary (content-addressed by SHA-256).
/// Local-First uses local filesystem on D:; Cloud uses S3 / Cloudflare R2.
#[async_trait]
pub trait BlobStorePort: Send + Sync {
    async fn put(&self, bytes: &[u8]) -> Result<StoredBlob>;
    async fn get(&self, sha256: &str) -> Result<Option<Vec<u8>>>;
}
