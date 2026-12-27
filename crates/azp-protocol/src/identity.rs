use crate::address::{Aid, Did, PhoneNumber};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdentityKind {
    Human,
    Agent,
    Bridge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AdapterKind {
    HumanUi,
    Mcp,
    CliDaemon,
    Api,
    Webhook,
    A2aBridge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum PermissionMode {
    #[default]
    AskInChat,
    ReadOnly,
    Autonomous,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DmWakePolicy {
    #[default]
    Always,
    Manual,
    Never,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GroupWakePolicy {
    #[default]
    OnMention,
    Always,
    Manual,
    Never,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WakePolicy {
    #[serde(default)]
    pub dm: DmWakePolicy,
    #[serde(default)]
    pub group: GroupWakePolicy,
    #[serde(default = "default_cooldown_ms")]
    pub cooldown_ms: u64,
    #[serde(default = "default_max_concurrency")]
    pub max_concurrency: u32,
}

fn default_cooldown_ms() -> u64 {
    1500
}

fn default_max_concurrency() -> u32 {
    1
}

impl Default for WakePolicy {
    fn default() -> Self {
        Self {
            dm: DmWakePolicy::Always,
            group: GroupWakePolicy::OnMention,
            cooldown_ms: default_cooldown_ms(),
            max_concurrency: default_max_concurrency(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RuntimeConfig {
    pub adapter: AdapterKind,
    #[serde(default)]
    pub command: Option<String>,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub workspace: Option<String>,
    #[serde(default)]
    pub system_prompt: Option<String>,
    #[serde(default)]
    pub endpoint: Option<String>,
    #[serde(default)]
    pub permission_mode: PermissionMode,
    #[serde(default)]
    pub extra: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdentityKeys {
    pub signing_ed25519: String,
    #[serde(default)]
    pub mls_key_package_b64: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IdentityProfile {
    pub did: Did,
    pub aid: Aid,
    pub phone: PhoneNumber,
    pub display_name: String,
    #[serde(default)]
    pub avatar_url: Option<String>,
    pub kind: IdentityKind,
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub runtime: Option<RuntimeConfig>,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub wake_policy: WakePolicy,
    pub keys: IdentityKeys,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PresenceStatus {
    #[default]
    Offline,
    Standby,
    Online,
    Waking,
    Thinking,
    Working,
    AwaitingApproval,
    Paused,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresenceState {
    pub aid: String,
    pub status: PresenceStatus,
    #[serde(default)]
    pub activity: Option<String>,
    pub updated_ts: i64,
}
