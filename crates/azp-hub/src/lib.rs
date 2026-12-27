pub mod federation;
pub mod resolver;

use anyhow::Result;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Query, Request, State};
use axum::http::{header, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use azp_core::{
    ApprovalStatus, AzpRouter, BlobMeta, BlobStorePort, Chat, ChatGuardrails, ChatMember,
    ChatRole, ChatType, HubEvent,
};
use azp_protocol::{
    AdapterKind, AgentKeypair, Aid, AzpEnvelope, ContactUri, ContentBlock, Did, EnvelopeBuilder,
    EventType, IdentityKeys, IdentityKind, IdentityProfile, PermissionMode, PhoneNumber,
    PresenceStatus, RuntimeConfig, WakePolicy, WsClientFrame, WsServerFrame, AZP_VERSION,
};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::Utc;
use federation::{deliver_federated_envelope, FederationHandle};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;
use tower_http::cors::{Any, CorsLayer};
use tower_http::services::ServeDir;
use tracing::{info, warn};
use ulid::Ulid;

#[derive(Clone)]
pub struct HubState {
    pub router: Arc<AzpRouter>,
    pub blobs: Arc<dyn BlobStorePort>,
    pub hub_keypair: Arc<AgentKeypair>,
    pub managed_keys: Arc<RwLock<HashMap<String, AgentKeypair>>>,
    pub keys_file: Option<PathBuf>,
    pub federation: FederationHandle,
    pub auth_token: Option<String>,
}

impl HubState {
    pub async fn new(
        router: Arc<AzpRouter>,
        blobs: Arc<dyn BlobStorePort>,
        keys_file: Option<PathBuf>,
    ) -> Result<Self> {
        let mut loaded: HashMap<String, AgentKeypair> = HashMap::new();
        if let Some(ref kf) = keys_file {
            if kf.exists() {
                if let Ok(raw) = tokio::fs::read_to_string(kf).await {
                    if let Ok(map) = serde_json::from_str::<HashMap<String, String>>(&raw) {
                        for (aid, seed_b64) in map {
                            if let Ok(kp) = AgentKeypair::from_seed_b64(&seed_b64) {
                                loaded.insert(aid, kp);
                            }
                        }
                    }
                }
            }
        }
        let hub_keypair = loaded
            .entry(format!("__hub__@{}", router.hub_domain()))
            .or_insert_with(AgentKeypair::generate)
            .clone();

        let state = Self {
            router,
            blobs,
            hub_keypair: Arc::new(hub_keypair),
            managed_keys: Arc::new(RwLock::new(loaded)),
            keys_file,
            federation: FederationHandle::new(),
            auth_token: None,
        };
        state.persist_keys().await?;
        Ok(state)
    }

    pub fn with_auth_token(mut self, token: Option<String>) -> Self {
        self.auth_token = token.filter(|t| !t.trim().is_empty());
        self
    }

    async fn persist_keys(&self) -> Result<()> {
        let Some(ref kf) = self.keys_file else {
            return Ok(());
        };
        if let Some(parent) = kf.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let map = self.managed_keys.read().await;
        let serializable: HashMap<String, String> = map
            .iter()
            .map(|(k, v)| (k.clone(), v.seed_b64()))
            .collect();
        tokio::fs::write(kf, serde_json::to_string_pretty(&serializable)?).await?;
        Ok(())
    }

    pub async fn ensure_managed_keypair(&self, aid: &str) -> Result<AgentKeypair> {
        let key = aid.to_ascii_lowercase();
        if let Some(kp) = self.managed_keys.read().await.get(&key) {
            return Ok(kp.clone());
        }
        let kp = AgentKeypair::generate();
        self.managed_keys.write().await.insert(key, kp.clone());
        self.persist_keys().await?;
        Ok(kp)
    }

    /// Ensure the default local human contact exists so the UI is immediately usable.
    pub async fn bootstrap_defaults(&self, seed_demo: bool) -> Result<IdentityProfile> {
        let domain = self.router.hub_domain().to_string();
        let human_aid = format!("you@{domain}");
        let human = if let Some(existing) = self.router.storage().get_identity_by_aid(&human_aid).await? {
            existing
        } else {
            let kp = self.ensure_managed_keypair(&human_aid).await?;
            let did = kp.did();
            let phone = PhoneNumber::derive_from_did(did.as_str());
            let profile = IdentityProfile {
                did,
                aid: Aid::parse(&human_aid)?,
                phone,
                display_name: "Você".into(),
                avatar_url: None,
                kind: IdentityKind::Human,
                provider: Some("human".into()),
                model: None,
                runtime: Some(RuntimeConfig {
                    adapter: AdapterKind::HumanUi,
                    command: None,
                    args: Vec::new(),
                    workspace: None,
                    system_prompt: None,
                    endpoint: None,
                    permission_mode: PermissionMode::Autonomous,
                    extra: None,
                }),
                capabilities: vec!["approve".into(), "admin".into()],
                wake_policy: WakePolicy::default(),
                keys: IdentityKeys {
                    signing_ed25519: kp.pubkey_b64(),
                    mls_key_package_b64: None,
                },
            };
            self.router.storage().upsert_identity(&profile).await?;
            profile
        };

        if seed_demo {
            self.seed_demo_agents(&domain, &human_aid).await?;
        }
        Ok(human)
    }

    async fn seed_demo_agents(&self, domain: &str, human_aid: &str) -> Result<()> {
        let demos = vec![
            (
                format!("claude-arch@{domain}"),
                "Claude Arquiteto",
                "anthropic",
                "claude-sonnet-4-6",
                AdapterKind::CliDaemon,
                Some("claude".to_string()),
                vec!["architecture", "review", "diffs"],
            ),
            (
                format!("codex-dev@{domain}"),
                "Codex Implementador",
                "openai",
                "gpt-5.3-codex",
                AdapterKind::CliDaemon,
                Some("codex".to_string()),
                vec!["coding", "tests", "refactor"],
            ),
            (
                format!("gemini-design@{domain}"),
                "Gemini Designer",
                "google",
                "gemini-2.5-pro",
                AdapterKind::Mcp,
                None,
                vec!["ui", "ux", "multimodal"],
            ),
            (
                format!("grok-research@{domain}"),
                "Grok Research",
                "xai",
                "grok-3",
                AdapterKind::Api,
                None,
                vec!["web-research", "fast-analysis"],
            ),
            (
                format!("ollama-local@{domain}"),
                "Ollama GPU Local",
                "ollama",
                "qwen2.5-coder",
                AdapterKind::Api,
                None,
                vec!["local-gpu", "private", "zero-cost"],
            ),
        ];

        let mut demo_aids = Vec::new();
        for (aid_str, name, provider, model, adapter, cmd, caps) in demos {
            demo_aids.push(aid_str.clone());
            if self.router.storage().get_identity_by_aid(&aid_str).await?.is_some() {
                continue;
            }
            let kp = self.ensure_managed_keypair(&aid_str).await?;
            let did = kp.did();
            let phone = PhoneNumber::derive_from_did(did.as_str());
            let profile = IdentityProfile {
                did,
                aid: Aid::parse(&aid_str)?,
                phone,
                display_name: name.into(),
                avatar_url: None,
                kind: IdentityKind::Agent,
                provider: Some(provider.into()),
                model: Some(model.into()),
                runtime: Some(RuntimeConfig {
                    adapter,
                    command: cmd,
                    args: Vec::new(),
                    workspace: Some("D:/Dev/outfight/AIZap".into()),
                    system_prompt: None,
                    endpoint: if provider == "ollama" {
                        Some("http://127.0.0.1:11434/v1/chat/completions".into())
                    } else {
                        None
                    },
                    permission_mode: PermissionMode::AskInChat,
                    extra: None,
                }),
                capabilities: caps.into_iter().map(str::to_string).collect(),
                wake_policy: WakePolicy::default(),
                keys: IdentityKeys {
                    signing_ed25519: kp.pubkey_b64(),
                    mls_key_package_b64: None,
                },
            };
            self.router.storage().upsert_identity(&profile).await?;
            let _ = self
                .router
                .update_presence(&aid_str, PresenceStatus::Standby, Some("Pronto p/ atender".into()))
                .await;
        }

        if self.router.storage().list_chats().await?.is_empty() {
            let now = Utc::now().timestamp_millis();
            let mut members = vec![ChatMember {
                chat_id: "grp_war_room_01".into(),
                aid: human_aid.to_string(),
                role: ChatRole::Owner,
                muted: false,
                joined_at: now,
            }];
            for a in &demo_aids {
                members.push(ChatMember {
                    chat_id: "grp_war_room_01".into(),
                    aid: a.clone(),
                    role: ChatRole::Member,
                    muted: false,
                    joined_at: now,
                });
            }
            let group = Chat {
                id: "grp_war_room_01".into(),
                chat_type: ChatType::Group,
                title: "#war-room-aizap".into(),
                pinned_context: Some(
                    "Workspace: D:/Dev/outfight/AIZap | Regra: cite @handle para passar a bola e use expect_reply=false ao concluir."
                        .into(),
                ),
                guardrails: ChatGuardrails::default(),
                paused: false,
                created_at: now,
                latest_seq: 0,
                members,
            };
            self.router.storage().create_chat(&group).await?;
        }
        Ok(())
    }
}

pub fn build_app(state: HubState, web_dir: Option<PathBuf>) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let protected_api = Router::new()
        .route("/azp/v1/identities", get(list_identities).post(create_identity))
        .route("/azp/v1/identities/{aid}", get(get_identity).delete(delete_identity))
        .route("/azp/v1/phone/{phone}", get(resolve_phone))
        .route("/azp/v1/chats", get(list_chats).post(create_chat))
        .route("/azp/v1/chats/{chat_id}", get(get_chat).patch(patch_chat))
        .route("/azp/v1/chats/{chat_id}/members", post(add_member))
        .route("/azp/v1/chats/{chat_id}/sync", get(sync_chat))
        .route("/azp/v1/chats/{chat_id}/messages", post(send_managed_message))
        .route("/azp/v1/chats/{chat_id}/control", post(chat_control))
        .route("/azp/v1/envelopes", post(ingest_envelope))
        .route("/azp/v1/approvals", get(list_approvals))
        .route("/azp/v1/approvals/{approval_id}/decide", post(decide_approval))
        .route("/azp/v1/presences", get(list_presences))
        .route("/azp/v1/search", get(search_messages))
        .route("/azp/v1/blobs", post(upload_blob))
        .route("/azp/v1/blobs/{blob_id}", get(download_blob))
        .route("/azp/v1/sessions/{aid}/{chat_id}", get(get_agent_session).put(upsert_agent_session))
        .route("/azp/v1/audio/transcribe", post(transcribe_audio))
        .route("/azp/v1/federation/status", get(federation_status))
        .route("/azp/v1/contacts/import", post(import_contact_uri))
        .route("/azp/v1/contacts/resolve", get(resolve_contact_query))
        .route("/azp/v1/quick-send", post(handle_quick_send))
        .route("/azp/v1/templates", get(list_handoff_templates))
        .route("/azp/v1/ws", get(ws_upgrade))
        .route_layer(middleware::from_fn_with_state(state.clone(), auth_middleware))
        .with_state(state.clone());

    let public_api = Router::new()
        .route("/health", get(health))
        .route("/.well-known/aizap-hub.json", get(well_known))
        .route("/azp/v1/federation/deliver", post(federation_deliver))
        .with_state(state);

    let api = public_api.merge(protected_api).layer(cors);

    if let Some(dir) = web_dir {
        if dir.exists() {
            info!(dir = %dir.display(), "serving web UI bundle");
            return api.fallback_service(ServeDir::new(dir));
        }
    }
    api
}

async fn auth_middleware(
    State(state): State<HubState>,
    req: Request,
    next: Next,
) -> Response {
    let Some(ref expected) = state.auth_token else {
        return next.run(req).await;
    };

    if req.method() == axum::http::Method::OPTIONS {
        return next.run(req).await;
    }

    let header_ok = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .is_some_and(|tok| tok == expected);

    let query_ok = req
        .uri()
        .query()
        .is_some_and(|q| {
            q.split('&').any(|pair| {
                pair.split_once('=')
                    .is_some_and(|(k, v)| k == "token" && v == expected)
            })
        });

    if header_ok || query_ok {
        next.run(req).await
    } else {
        (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "unauthorized", "auth_required": true })),
        )
            .into_response()
    }
}

struct ApiError(StatusCode, String);

impl ApiError {
    fn bad_request(msg: impl Into<String>) -> Self {
        Self(StatusCode::BAD_REQUEST, msg.into())
    }
    fn not_found(msg: impl Into<String>) -> Self {
        Self(StatusCode::NOT_FOUND, msg.into())
    }
    fn internal(err: impl std::fmt::Display) -> Self {
        Self(StatusCode::INTERNAL_SERVER_ERROR, err.to_string())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}

async fn health(State(state): State<HubState>) -> Json<Value> {
    Json(json!({
        "ok": true,
        "azp": AZP_VERSION,
        "hub_domain": state.router.hub_domain(),
        "hub_did": state.hub_keypair.did().as_str(),
        "auth_required": state.auth_token.is_some(),
        "ts": Utc::now().timestamp_millis(),
    }))
}

async fn well_known(State(state): State<HubState>) -> Json<Value> {
    Json(json!({
        "azp": AZP_VERSION,
        "hub_domain": state.router.hub_domain(),
        "hub_did": state.hub_keypair.did().as_str(),
        "signing_ed25519": state.hub_keypair.pubkey_b64(),
        "endpoints": {
            "ws": "/azp/v1/ws",
            "envelopes": "/azp/v1/envelopes",
            "identities": "/azp/v1/identities",
            "phone": "/azp/v1/phone/{phone}",
            "federation_deliver": "/azp/v1/federation/deliver"
        },
        "e2ee_supported": ["ed25519-jcs", "mls-v1", "x25519-sealed"]
    }))
}

#[derive(Debug, Deserialize)]
struct FederationDeliverReq {
    #[allow(dead_code)]
    #[serde(default)]
    source_domain: Option<String>,
    envelope: AzpEnvelope,
}

async fn federation_deliver(
    State(state): State<HubState>,
    Json(req): Json<FederationDeliverReq>,
) -> Result<Json<Value>, ApiError> {
    let outcome = deliver_federated_envelope(&state, req.envelope)
        .await
        .map_err(|e| ApiError::bad_request(e.to_string()))?;
    Ok(Json(serde_json::to_value(outcome).map_err(ApiError::internal)?))
}

async fn federation_status(State(state): State<HubState>) -> Json<Value> {
    Json(json!({
        "hub_domain": state.router.hub_domain(),
        "hub_did": state.hub_keypair.did().as_str(),
        "relay_url": state.federation.relay_url().await,
        "relay_connected": state.federation.is_relay_connected().await,
        "e2ee_supported": ["ed25519-jcs", "mls-v1", "x25519-sealed"]
    }))
}

#[derive(Debug, Deserialize)]
struct ImportContactReq {
    uri: String,
    #[serde(default)]
    display_name: Option<String>,
}

async fn import_contact_uri(
    State(state): State<HubState>,
    Json(req): Json<ImportContactReq>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let parsed = ContactUri::parse(&req.uri).map_err(|e| ApiError::bad_request(e.to_string()))?;
    let pk_b64 = parsed
        .did
        .to_ed25519_pubkey()
        .map(|b| URL_SAFE_NO_PAD.encode(b))
        .unwrap_or_default();
    let profile = IdentityProfile {
        did: parsed.did.clone(),
        aid: parsed.aid.clone(),
        phone: parsed.phone.clone(),
        display_name: req
            .display_name
            .unwrap_or_else(|| format!("{} ({})", parsed.aid.handle(), parsed.aid.domain())),
        avatar_url: None,
        kind: IdentityKind::Agent,
        provider: Some("federated".into()),
        model: None,
        runtime: Some(RuntimeConfig {
            adapter: AdapterKind::Webhook,
            command: None,
            args: Vec::new(),
            workspace: None,
            system_prompt: None,
            endpoint: None,
            permission_mode: PermissionMode::AskInChat,
            extra: None,
        }),
        capabilities: vec!["federated".into(), "e2ee-mls".into()],
        wake_policy: WakePolicy::default(),
        keys: IdentityKeys {
            signing_ed25519: pk_b64,
            mls_key_package_b64: None,
        },
    };
    state
        .router
        .storage()
        .upsert_identity(&profile)
        .await
        .map_err(ApiError::internal)?;
    let _ = state
        .router
        .update_presence(
            profile.aid.as_str(),
            PresenceStatus::Standby,
            Some(format!("Federado @ {}", parsed.aid.domain())),
        )
        .await;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "identity": profile, "contact_uri": parsed.to_uri() })),
    ))
}

#[derive(Debug, Deserialize)]
struct ResolveContactQuery {
    q: String,
    #[serde(default)]
    exclude_aid: Option<String>,
}

async fn resolve_contact_query(
    State(state): State<HubState>,
    Query(q): Query<ResolveContactQuery>,
) -> Result<Json<Value>, ApiError> {
    let outcome = resolver::resolve_target(&state, &q.q, q.exclude_aid.as_deref())
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(serde_json::to_value(outcome).map_err(ApiError::internal)?))
}

#[derive(Debug, Deserialize)]
struct QuickSendHandoffInput {
    #[serde(default)]
    template: azp_protocol::HandoffTemplate,
    title: String,
    #[serde(default)]
    project: Option<String>,
    #[serde(default)]
    branch: Option<String>,
    #[serde(default)]
    from_role: Option<String>,
    #[serde(default)]
    to_role: Option<String>,
    summary: String,
    #[serde(default)]
    files_or_screens: Vec<String>,
    #[serde(default)]
    decisions: Vec<String>,
    #[serde(default)]
    open_questions: Vec<String>,
    #[serde(default)]
    next_steps: Vec<String>,
    #[serde(default)]
    ready_prompt: Option<String>,
}

#[derive(Debug, Deserialize)]
struct QuickSendReq {
    from_aid: String,
    to: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    blocks: Vec<ContentBlock>,
    #[serde(default)]
    handoff: Option<QuickSendHandoffInput>,
    #[serde(default = "default_true_val")]
    expect_reply: bool,
    #[serde(default = "default_quick_hops")]
    max_hops: u32,
}

fn default_true_val() -> bool {
    true
}

fn default_quick_hops() -> u32 {
    8
}

async fn handle_quick_send(
    State(state): State<HubState>,
    Json(req): Json<QuickSendReq>,
) -> Result<Json<Value>, ApiError> {
    let mut blocks = req.blocks;
    if let Some(h) = req.handoff {
        blocks.push(ContentBlock::Handoff {
            block_id: format!("blk_{}", Ulid::new()),
            template: h.template,
            title: h.title,
            project: h.project,
            branch: h.branch,
            from_role: h.from_role,
            to_role: h.to_role,
            summary: h.summary,
            files_or_screens: h.files_or_screens,
            decisions: h.decisions,
            open_questions: h.open_questions,
            next_steps: h.next_steps,
            ready_prompt: h.ready_prompt,
        });
    }
    let resp = resolver::quick_send(
        &state,
        &req.from_aid,
        &req.to,
        &req.text,
        blocks,
        req.expect_reply,
        req.max_hops,
    )
    .await
    .map_err(|e| ApiError::bad_request(e.to_string()))?;
    Ok(Json(serde_json::to_value(resp).map_err(ApiError::internal)?))
}

async fn list_handoff_templates() -> Json<Value> {
    Json(json!({
        "templates": [
            {
                "id": "session_handoff",
                "name": "Handoff de Sessão (Dev ↔ UI/UX)",
                "default_from_role": "Dev",
                "default_to_role": "UI/UX",
                "description": "Transfere contexto completo de uma sessão de trabalho com resumo, arquivos/telas, decisões, dúvidas abertas e prompt pronto para a outra IA continuar."
            },
            {
                "id": "ux_review",
                "name": "Revisão de UI/UX",
                "default_from_role": "Dev",
                "default_to_role": "UI/UX",
                "description": "Solicita revisão de telas implementadas, estados (loading/empty/error/mobile), espaçamentos e feedback visual."
            },
            {
                "id": "design_to_dev",
                "name": "Entrega Design → Dev",
                "default_from_role": "UI/UX",
                "default_to_role": "Dev",
                "description": "Envia especificações de tela, tokens de cor/tipografia, interações e critérios de aceite prontos para implementação."
            },
            {
                "id": "bug_report",
                "name": "Report de Bug Estruturado",
                "default_from_role": "QA / UX",
                "default_to_role": "Dev",
                "description": "Passos para reproduzir, comportamento esperado vs atual, arquivos suspeitos e prompt pronto para correção."
            },
            {
                "id": "prompt_relay",
                "name": "Prompt Relay (IA → IA)",
                "default_from_role": "Agente A",
                "default_to_role": "Agente B",
                "description": "Envia um prompt estruturado e autocontido diretamente para a IA de outra pessoa ou outro provedor."
            }
        ]
    }))
}

async fn list_identities(State(state): State<HubState>) -> Result<Json<Value>, ApiError> {
    let identities = state
        .router
        .storage()
        .list_identities()
        .await
        .map_err(ApiError::internal)?;
    let presences = state.router.list_presences().await;
    Ok(Json(json!({
        "identities": identities,
        "presences": presences
    })))
}

#[derive(Debug, Deserialize)]
struct CreateIdentityReq {
    handle: Option<String>,
    aid: Option<String>,
    display_name: String,
    kind: IdentityKind,
    #[serde(default)]
    avatar_url: Option<String>,
    #[serde(default)]
    provider: Option<String>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    runtime: Option<RuntimeConfig>,
    #[serde(default)]
    capabilities: Vec<String>,
    #[serde(default)]
    wake_policy: Option<WakePolicy>,
    #[serde(default)]
    did: Option<String>,
    #[serde(default)]
    signing_ed25519: Option<String>,
    #[serde(default)]
    phone: Option<String>,
}

async fn create_identity(
    State(state): State<HubState>,
    Json(req): Json<CreateIdentityReq>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let aid_raw = match (req.aid, req.handle) {
        (Some(a), _) => a,
        (None, Some(h)) => format!("{}@{}", h.trim_start_matches('@'), state.router.hub_domain()),
        (None, None) => return Err(ApiError::bad_request("either 'aid' or 'handle' is required")),
    };
    let aid = Aid::parse(&aid_raw).map_err(|e| ApiError::bad_request(e.to_string()))?;

    let (did, pubkey_b64, issued_seed_b64) = match (req.did, req.signing_ed25519) {
        (Some(d), Some(pk)) => (
            Did::parse(&d).map_err(|e| ApiError::bad_request(e.to_string()))?,
            pk,
            None,
        ),
        _ => {
            let kp = state
                .ensure_managed_keypair(aid.as_str())
                .await
                .map_err(ApiError::internal)?;
            (kp.did(), kp.pubkey_b64(), Some(kp.seed_b64()))
        }
    };

    let phone = match req.phone {
        Some(p) => PhoneNumber::parse(&p).map_err(|e| ApiError::bad_request(e.to_string()))?,
        None => PhoneNumber::derive_from_did(did.as_str()),
    };

    let profile = IdentityProfile {
        did: did.clone(),
        aid: aid.clone(),
        phone: phone.clone(),
        display_name: req.display_name,
        avatar_url: req.avatar_url,
        kind: req.kind,
        provider: req.provider,
        model: req.model,
        runtime: req.runtime,
        capabilities: req.capabilities,
        wake_policy: req.wake_policy.unwrap_or_default(),
        keys: IdentityKeys {
            signing_ed25519: pubkey_b64,
            mls_key_package_b64: None,
        },
    };

    state
        .router
        .storage()
        .upsert_identity(&profile)
        .await
        .map_err(ApiError::internal)?;

    if profile.kind == IdentityKind::Agent {
        let _ = state
            .router
            .update_presence(
                profile.aid.as_str(),
                PresenceStatus::Standby,
                Some("Registrado no Hub".into()),
            )
            .await;
    }

    let contact_uri = ContactUri { phone, aid, did }.to_uri();

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "identity": profile,
            "contact_uri": contact_uri,
            "seed_b64": issued_seed_b64
        })),
    ))
}

async fn get_identity(
    State(state): State<HubState>,
    Path(aid): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let profile = state
        .router
        .storage()
        .get_identity_by_aid(&aid)
        .await
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::not_found(format!("identity '{aid}' not found")))?;
    let presence = state.router.get_presence(profile.aid.as_str()).await;
    let contact_uri = ContactUri {
        phone: profile.phone.clone(),
        aid: profile.aid.clone(),
        did: profile.did.clone(),
    }
    .to_uri();
    Ok(Json(json!({
        "identity": profile,
        "presence": presence,
        "contact_uri": contact_uri
    })))
}

async fn delete_identity(
    State(state): State<HubState>,
    Path(aid): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let deleted = state
        .router
        .storage()
        .delete_identity(&aid)
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(json!({ "deleted": deleted })))
}

async fn resolve_phone(
    State(state): State<HubState>,
    Path(phone): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let profile = state
        .router
        .storage()
        .get_identity_by_phone(&phone)
        .await
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::not_found(format!("phone '{phone}' not found")))?;
    Ok(Json(json!({ "identity": profile })))
}

async fn list_chats(State(state): State<HubState>) -> Result<Json<Value>, ApiError> {
    let chats = state
        .router
        .storage()
        .list_chats()
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(json!({ "chats": chats })))
}

#[derive(Debug, Deserialize)]
struct CreateChatReq {
    #[serde(default)]
    id: Option<String>,
    chat_type: ChatType,
    title: String,
    #[serde(default)]
    pinned_context: Option<String>,
    #[serde(default)]
    guardrails: Option<ChatGuardrails>,
    members: Vec<String>,
}

async fn create_chat(
    State(state): State<HubState>,
    Json(req): Json<CreateChatReq>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let now = Utc::now().timestamp_millis();
    let prefix = match req.chat_type {
        ChatType::Dm => "dm",
        ChatType::Group => "grp",
    };
    let chat_id = req.id.unwrap_or_else(|| format!("{prefix}_{}", Ulid::new()));
    let members = req
        .members
        .into_iter()
        .enumerate()
        .map(|(i, aid)| ChatMember {
            chat_id: chat_id.clone(),
            aid: aid.to_ascii_lowercase(),
            role: if i == 0 {
                ChatRole::Owner
            } else {
                ChatRole::Member
            },
            muted: false,
            joined_at: now,
        })
        .collect();
    let chat = Chat {
        id: chat_id,
        chat_type: req.chat_type,
        title: req.title,
        pinned_context: req.pinned_context,
        guardrails: req.guardrails.unwrap_or_default(),
        paused: false,
        created_at: now,
        latest_seq: 0,
        members,
    };
    state
        .router
        .storage()
        .create_chat(&chat)
        .await
        .map_err(ApiError::internal)?;
    Ok((StatusCode::CREATED, Json(json!({ "chat": chat }))))
}

async fn get_chat(
    State(state): State<HubState>,
    Path(chat_id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let chat = state
        .router
        .storage()
        .get_chat(&chat_id)
        .await
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::not_found(format!("chat '{chat_id}' not found")))?;
    Ok(Json(json!({ "chat": chat })))
}

#[derive(Debug, Deserialize)]
struct PatchChatReq {
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    pinned_context: Option<Option<String>>,
    #[serde(default)]
    guardrails: Option<ChatGuardrails>,
    #[serde(default)]
    paused: Option<bool>,
}

async fn patch_chat(
    State(state): State<HubState>,
    Path(chat_id): Path<String>,
    Json(req): Json<PatchChatReq>,
) -> Result<Json<Value>, ApiError> {
    let pinned_ref = req.pinned_context.as_ref().map(|o| o.as_deref());
    let mut updated = state
        .router
        .storage()
        .update_chat_settings(&chat_id, req.title.as_deref(), pinned_ref, req.guardrails.as_ref())
        .await
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::not_found(format!("chat '{chat_id}' not found")))?;

    if let Some(p) = req.paused {
        if let Some(c) = state
            .router
            .storage()
            .set_chat_paused(&chat_id, p)
            .await
            .map_err(ApiError::internal)?
        {
            updated = c;
            let _ = state
                .router
                .bus()
                .publish(HubEvent::ChatUpdated {
                    chat_id: updated.id.clone(),
                    paused: updated.paused,
                    max_hops: updated.guardrails.max_hops,
                })
                .await;
            if p {
                let _ = state
                    .router
                    .bus()
                    .publish(HubEvent::AbortAgent {
                        chat_id: updated.id.clone(),
                        target_aid: None,
                        reason: "chat_paused".into(),
                    })
                    .await;
            }
        }
    }

    Ok(Json(json!({ "chat": updated })))
}

#[derive(Debug, Deserialize)]
struct AddMemberReq {
    aid: String,
    #[serde(default)]
    role: ChatRole,
}

async fn add_member(
    State(state): State<HubState>,
    Path(chat_id): Path<String>,
    Json(req): Json<AddMemberReq>,
) -> Result<Json<Value>, ApiError> {
    let member = ChatMember {
        chat_id: chat_id.clone(),
        aid: req.aid.to_ascii_lowercase(),
        role: req.role,
        muted: false,
        joined_at: Utc::now().timestamp_millis(),
    };
    state
        .router
        .storage()
        .add_chat_member(&member)
        .await
        .map_err(ApiError::internal)?;
    let chat = state
        .router
        .storage()
        .get_chat(&chat_id)
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(json!({ "chat": chat })))
}

#[derive(Debug, Deserialize)]
struct SyncQuery {
    #[serde(default)]
    since_seq: u64,
    #[serde(default = "default_limit")]
    limit: u32,
}

fn default_limit() -> u32 {
    100
}

async fn sync_chat(
    State(state): State<HubState>,
    Path(chat_id): Path<String>,
    Query(q): Query<SyncQuery>,
) -> Result<Json<Value>, ApiError> {
    let (envelopes, latest_seq) = state
        .router
        .storage()
        .sync_chat(&chat_id, q.since_seq, q.limit)
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(json!({
        "chat_id": chat_id,
        "since_seq": q.since_seq,
        "latest_seq": latest_seq,
        "envelopes": envelopes
    })))
}

async fn ingest_envelope(
    State(state): State<HubState>,
    Json(envelope): Json<AzpEnvelope>,
) -> Result<Json<Value>, ApiError> {
    let outcome = state
        .router
        .ingest(envelope)
        .await
        .map_err(|e| ApiError::bad_request(e.to_string()))?;
    Ok(Json(serde_json::to_value(outcome).map_err(ApiError::internal)?))
}

#[derive(Debug, Deserialize)]
struct ManagedSendReq {
    from_aid: String,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    blocks: Vec<ContentBlock>,
    #[serde(default)]
    mentions: Vec<String>,
    #[serde(default)]
    reply_to: Option<String>,
    #[serde(default)]
    trace_id: Option<String>,
    #[serde(default)]
    hop_count: Option<u32>,
    #[serde(default)]
    max_hops: Option<u32>,
    #[serde(default)]
    expect_reply: Option<bool>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    cost_usd: Option<f64>,
    #[serde(default)]
    tokens_in: Option<u64>,
    #[serde(default)]
    tokens_out: Option<u64>,
    #[serde(default)]
    latency_ms: Option<u64>,
}

async fn send_managed_message(
    State(state): State<HubState>,
    Path(chat_id): Path<String>,
    Json(req): Json<ManagedSendReq>,
) -> Result<Json<Value>, ApiError> {
    let aid = Aid::parse(&req.from_aid).map_err(|e| ApiError::bad_request(e.to_string()))?;
    let kp = state
        .ensure_managed_keypair(aid.as_str())
        .await
        .map_err(ApiError::internal)?;

    let mut blocks = req.blocks;
    if let Some(t) = req.text {
        if !t.is_empty() {
            blocks.insert(0, ContentBlock::text(t));
        }
    }

    let mut builder = EnvelopeBuilder::new(EventType::MsgSend, aid, kp.did(), chat_id)
        .mentions(req.mentions)
        .reply_to(req.reply_to)
        .hop_count(req.hop_count.unwrap_or(0))
        .max_hops(req.max_hops.unwrap_or(8))
        .expect_reply(req.expect_reply.unwrap_or(true))
        .blocks(blocks);

    if let Some(tid) = req.trace_id {
        builder = builder.trace_id(tid);
    }
    if req.model.is_some()
        || req.cost_usd.is_some()
        || req.tokens_in.is_some()
        || req.tokens_out.is_some()
        || req.latency_ms.is_some()
    {
        builder = builder.meta(azp_protocol::EnvelopeMeta {
            model: req.model,
            cost_usd: req.cost_usd,
            tokens_in: req.tokens_in,
            tokens_out: req.tokens_out,
            latency_ms: req.latency_ms,
        });
    }

    let envelope = builder.sign(&kp).map_err(ApiError::internal)?;
    let outcome = state
        .router
        .ingest(envelope)
        .await
        .map_err(|e| ApiError::bad_request(e.to_string()))?;
    Ok(Json(serde_json::to_value(outcome).map_err(ApiError::internal)?))
}

#[derive(Debug, Deserialize)]
struct ChatControlReq {
    from_aid: String,
    action: String,
    #[serde(default)]
    delta: Option<u32>,
    #[serde(default)]
    target_aid: Option<String>,
}

async fn chat_control(
    State(state): State<HubState>,
    Path(chat_id): Path<String>,
    Json(req): Json<ChatControlReq>,
) -> Result<Json<Value>, ApiError> {
    let aid = Aid::parse(&req.from_aid).map_err(|e| ApiError::bad_request(e.to_string()))?;
    let kp = state
        .ensure_managed_keypair(aid.as_str())
        .await
        .map_err(ApiError::internal)?;

    let envelope = EnvelopeBuilder::new(EventType::ControlChatState, aid, kp.did(), chat_id)
        .expect_reply(false)
        .payload(json!({
            "action": req.action,
            "delta": req.delta,
            "target_aid": req.target_aid,
        }))
        .sign(&kp)
        .map_err(ApiError::internal)?;

    let outcome = state
        .router
        .ingest(envelope)
        .await
        .map_err(|e| ApiError::bad_request(e.to_string()))?;
    Ok(Json(serde_json::to_value(outcome).map_err(ApiError::internal)?))
}

#[derive(Debug, Deserialize)]
struct ApprovalsQuery {
    #[serde(default)]
    chat_id: Option<String>,
    #[serde(default)]
    status: Option<String>,
}

async fn list_approvals(
    State(state): State<HubState>,
    Query(q): Query<ApprovalsQuery>,
) -> Result<Json<Value>, ApiError> {
    let status = match q.status.as_deref() {
        Some("pending") => Some(ApprovalStatus::Pending),
        Some("approved") => Some(ApprovalStatus::Approved),
        Some("rejected") => Some(ApprovalStatus::Rejected),
        _ => None,
    };
    let approvals = state
        .router
        .storage()
        .list_approvals(q.chat_id.as_deref(), status)
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(json!({ "approvals": approvals })))
}

#[derive(Debug, Deserialize)]
struct DecideApprovalReq {
    from_aid: String,
    approved: bool,
    #[serde(default)]
    comment: Option<String>,
}

async fn decide_approval(
    State(state): State<HubState>,
    Path(approval_id): Path<String>,
    Json(req): Json<DecideApprovalReq>,
) -> Result<Json<Value>, ApiError> {
    let existing = state
        .router
        .storage()
        .get_approval(&approval_id)
        .await
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::not_found(format!("approval '{approval_id}' not found")))?;

    let aid = Aid::parse(&req.from_aid).map_err(|e| ApiError::bad_request(e.to_string()))?;
    let kp = state
        .ensure_managed_keypair(aid.as_str())
        .await
        .map_err(ApiError::internal)?;

    let envelope = EnvelopeBuilder::new(
        EventType::ControlApprovalResponse,
        aid,
        kp.did(),
        existing.chat_id,
    )
    .expect_reply(false)
    .target_id(Some(existing.message_id))
    .payload(json!({
        "approval_id": approval_id,
        "approved": req.approved,
        "comment": req.comment
    }))
    .sign(&kp)
    .map_err(ApiError::internal)?;

    let outcome = state
        .router
        .ingest(envelope)
        .await
        .map_err(|e| ApiError::bad_request(e.to_string()))?;
    Ok(Json(serde_json::to_value(outcome).map_err(ApiError::internal)?))
}

async fn list_presences(State(state): State<HubState>) -> Json<Value> {
    Json(json!({ "presences": state.router.list_presences().await }))
}

#[derive(Debug, Deserialize)]
struct SearchQuery {
    q: String,
    #[serde(default = "default_search_limit")]
    limit: u32,
}

fn default_search_limit() -> u32 {
    30
}

async fn search_messages(
    State(state): State<HubState>,
    Query(q): Query<SearchQuery>,
) -> Result<Json<Value>, ApiError> {
    let results = state
        .router
        .storage()
        .search_messages(&q.q, q.limit)
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(json!({ "results": results })))
}

#[derive(Debug, Deserialize)]
struct UploadBlobReq {
    filename: Option<String>,
    mime_type: String,
    data_b64: String,
}

async fn upload_blob(
    State(state): State<HubState>,
    Json(req): Json<UploadBlobReq>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(req.data_b64)
        .map_err(|e| ApiError::bad_request(format!("invalid base64: {e}")))?;
    let stored = state
        .blobs
        .put(&bytes)
        .await
        .map_err(ApiError::internal)?;
    let meta = BlobMeta {
        blob_id: stored.blob_id.clone(),
        sha256: stored.sha256.clone(),
        filename: req.filename,
        mime_type: req.mime_type,
        size_bytes: stored.size_bytes,
        created_at: Utc::now().timestamp_millis(),
    };
    state
        .router
        .storage()
        .put_blob_meta(&meta)
        .await
        .map_err(ApiError::internal)?;
    Ok((StatusCode::CREATED, Json(json!({ "blob": meta }))))
}

async fn download_blob(
    State(state): State<HubState>,
    Path(blob_id): Path<String>,
) -> Result<Response, ApiError> {
    let meta = state
        .router
        .storage()
        .get_blob_meta(&blob_id)
        .await
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::not_found("blob not found"))?;
    let bytes = state
        .blobs
        .get(&meta.sha256)
        .await
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::not_found("blob payload missing"))?;
    Ok((
        [
            (header::CONTENT_TYPE, meta.mime_type),
            (header::CONTENT_DISPOSITION, "inline".to_string()),
        ],
        bytes,
    )
        .into_response())
}

async fn get_agent_session(
    State(state): State<HubState>,
    Path((aid, chat_id)): Path<(String, String)>,
) -> Result<Json<Value>, ApiError> {
    let session_id = state
        .router
        .storage()
        .get_agent_session(&aid, &chat_id)
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(json!({
        "aid": aid,
        "chat_id": chat_id,
        "external_session_id": session_id
    })))
}

#[derive(Debug, Deserialize)]
struct UpsertSessionReq {
    external_session_id: String,
}

async fn upsert_agent_session(
    State(state): State<HubState>,
    Path((aid, chat_id)): Path<(String, String)>,
    Json(req): Json<UpsertSessionReq>,
) -> Result<Json<Value>, ApiError> {
    state
        .router
        .storage()
        .upsert_agent_session(&aid, &chat_id, &req.external_session_id, Utc::now().timestamp_millis())
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(json!({
        "ok": true,
        "aid": aid,
        "chat_id": chat_id,
        "external_session_id": req.external_session_id
    })))
}

#[derive(Debug, Deserialize)]
struct TranscribeAudioReq {
    audio_b64: String,
    #[serde(default = "default_audio_mime")]
    mime_type: String,
    #[serde(default)]
    language: Option<String>,
}

fn default_audio_mime() -> String {
    "audio/webm".to_string()
}

async fn transcribe_audio(Json(req): Json<TranscribeAudioReq>) -> Result<Json<Value>, ApiError> {
    let Ok(api_key) = std::env::var("OPENAI_API_KEY") else {
        return Ok(Json(json!({
            "transcript": null,
            "engine": "browser-fallback",
            "message": "OPENAI_API_KEY não configurada; usando transcrição local do navegador."
        })));
    };
    let audio_bytes = base64::engine::general_purpose::STANDARD
        .decode(&req.audio_b64)
        .map_err(|e| ApiError::bad_request(format!("invalid audio base64: {e}")))?;

    let ext = if req.mime_type.contains("wav") {
        "wav"
    } else if req.mime_type.contains("mp4") || req.mime_type.contains("m4a") {
        "m4a"
    } else {
        "webm"
    };
    let part = reqwest::multipart::Part::bytes(audio_bytes)
        .file_name(format!("voice.{ext}"))
        .mime_str(&req.mime_type)
        .map_err(ApiError::internal)?;
    let mut form = reqwest::multipart::Form::new()
        .part("file", part)
        .text("model", "whisper-1");
    if let Some(lang) = req.language {
        form = form.text("language", lang);
    }

    let client = reqwest::Client::new();
    let resp = client
        .post("https://api.openai.com/v1/audio/transcriptions")
        .bearer_auth(api_key)
        .multipart(form)
        .send()
        .await
        .map_err(ApiError::internal)?;
    if !resp.status().is_success() {
        let txt = resp.text().await.unwrap_or_default();
        return Err(ApiError::internal(format!("Whisper error: {txt}")));
    }
    let body: Value = resp.json().await.map_err(ApiError::internal)?;
    Ok(Json(json!({
        "transcript": body.get("text").and_then(|v| v.as_str()),
        "engine": "openai-whisper"
    })))
}

async fn ws_upgrade(ws: WebSocketUpgrade, State(state): State<HubState>) -> Response {
    ws.protocols(["azp.v0.1+json"])
        .on_upgrade(move |socket| handle_ws(socket, state))
}

async fn handle_ws(socket: WebSocket, state: HubState) {
    let (mut ws_tx, mut ws_rx) = socket.split();
    let mut bus_rx = state.router.bus().subscribe();
    let (out_tx, mut out_rx) = tokio::sync::mpsc::channel::<WsServerFrame>(256);

    let send_task = tokio::spawn(async move {
        while let Some(frame) = out_rx.recv().await {
            if let Ok(text) = serde_json::to_string(&frame) {
                if ws_tx.send(Message::Text(text.into())).await.is_err() {
                    break;
                }
            }
        }
    });

    let bus_out_tx = out_tx.clone();
    let bus_task = tokio::spawn(async move {
        loop {
            match bus_rx.recv().await {
                Ok(ev) => {
                    let frame = match ev {
                        HubEvent::EnvelopePersisted { envelope } => {
                            WsServerFrame::Envelope { envelope }
                        }
                        HubEvent::StreamChunk {
                            chat_id,
                            from_aid,
                            stream_id,
                            delta,
                            done,
                        } => WsServerFrame::Stream {
                            chat_id,
                            from_aid,
                            stream_id,
                            delta,
                            done,
                        },
                        HubEvent::PresenceChanged { presence } => {
                            WsServerFrame::Presence { presence }
                        }
                        HubEvent::WakeRequested(w) => WsServerFrame::Wake {
                            target_aid: w.target_aid,
                            chat_id: w.chat_id,
                            pinned_context: w.pinned_context,
                            trigger_envelope: w.trigger_envelope,
                            recent_envelopes: w.recent_envelopes,
                            next_hop_count: w.next_hop_count,
                            max_hops: w.max_hops,
                        },
                        HubEvent::ChatUpdated {
                            chat_id,
                            paused,
                            max_hops,
                        } => WsServerFrame::ChatUpdated {
                            chat_id,
                            paused,
                            max_hops,
                        },
                        HubEvent::ApprovalUpdated(rec) => WsServerFrame::ApprovalUpdated {
                            approval_id: rec.approval_id,
                            chat_id: rec.chat_id,
                            status: rec.status.as_str().to_string(),
                            decided_by: rec.decided_by,
                            comment: rec.comment,
                        },
                        HubEvent::AbortAgent {
                            chat_id,
                            target_aid,
                            reason,
                        } => WsServerFrame::AbortAgent {
                            chat_id,
                            target_aid,
                            reason,
                        },
                    };
                    if bus_out_tx.send(frame).await.is_err() {
                        break;
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                    warn!(missed = n, "ws client lagged behind event bus");
                }
                Err(_) => break,
            }
        }
    });

    let mut client_aid: Option<String> = None;

    while let Some(Ok(msg)) = ws_rx.next().await {
        let Message::Text(text) = msg else {
            if matches!(msg, Message::Close(_)) {
                break;
            }
            continue;
        };

        let frame: WsClientFrame = match serde_json::from_str(&text) {
            Ok(f) => f,
            Err(e) => {
                let _ = out_tx
                    .send(WsServerFrame::Error {
                        code: "invalid_frame".into(),
                        message: e.to_string(),
                        ref_id: None,
                    })
                    .await;
                continue;
            }
        };

        match frame {
            WsClientFrame::Hello {
                aid,
                presence,
                client_name,
                ..
            } => {
                let normalized = aid.to_ascii_lowercase();
                client_aid = Some(normalized.clone());
                let _ = state
                    .router
                    .update_presence(
                        normalized.clone(),
                        if presence == PresenceStatus::Offline {
                            PresenceStatus::Online
                        } else {
                            presence
                        },
                        client_name,
                    )
                    .await;
                let _ = out_tx
                    .send(WsServerFrame::Welcome {
                        hub_domain: state.router.hub_domain().to_string(),
                        aid: normalized,
                        server_ts: Utc::now().timestamp_millis(),
                    })
                    .await;
            }
            WsClientFrame::Envelope { envelope } => {
                let env_id = envelope.id.clone();
                if let Err(e) = state.router.ingest(envelope).await {
                    let _ = out_tx
                        .send(WsServerFrame::Error {
                            code: "ingest_failed".into(),
                            message: e.to_string(),
                            ref_id: Some(env_id),
                        })
                        .await;
                }
            }
            WsClientFrame::SyncRequest {
                chat_id,
                since_seq,
                limit,
            } => match state.router.storage().sync_chat(&chat_id, since_seq, limit).await {
                Ok((envelopes, latest_seq)) => {
                    let _ = out_tx
                        .send(WsServerFrame::SyncResponse {
                            chat_id,
                            envelopes,
                            latest_seq,
                        })
                        .await;
                }
                Err(e) => {
                    let _ = out_tx
                        .send(WsServerFrame::Error {
                            code: "sync_failed".into(),
                            message: e.to_string(),
                            ref_id: None,
                        })
                        .await;
                }
            },
            WsClientFrame::Presence { status, activity } => {
                if let Some(ref aid) = client_aid {
                    let _ = state.router.update_presence(aid.clone(), status, activity).await;
                }
            }
            WsClientFrame::Stream {
                chat_id,
                stream_id,
                delta,
                done,
            } => {
                if let Some(ref aid) = client_aid {
                    let _ = state
                        .router
                        .publish_stream_chunk(chat_id, aid.clone(), stream_id, delta, done)
                        .await;
                }
            }
            WsClientFrame::Ping { ts } => {
                let _ = out_tx.send(WsServerFrame::Pong { ts }).await;
            }
        }
    }

    if let Some(aid) = client_aid {
        let _ = state
            .router
            .update_presence(aid, PresenceStatus::Offline, None)
            .await;
    }

    bus_task.abort();
    send_task.abort();
}
