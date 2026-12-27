use crate::HubState;
use anyhow::Result;
use azp_core::{Chat, ChatGuardrails, ChatMember, ChatRole, ChatType, HubEvent, RoutingOutcome};
use azp_protocol::{
    verify_envelope, AdapterKind, AzpEnvelope, IdentityKeys, IdentityKind, IdentityProfile,
    PermissionMode, PhoneNumber, RuntimeConfig, WakePolicy,
};
use azp_relay::RelayFrame;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::Utc;
use futures_util::{SinkExt, StreamExt};
use std::collections::HashSet;
use std::sync::Arc;
use tokio::sync::{mpsc, RwLock};
use tokio_tungstenite::{connect_async, tungstenite::Message};
use tracing::{info, warn};

#[derive(Clone, Default)]
pub struct FederationHandle {
    relay_url: Arc<RwLock<Option<String>>>,
    relay_tx: Arc<RwLock<Option<mpsc::Sender<RelayFrame>>>>,
    http: reqwest::Client,
}

impl FederationHandle {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn relay_url(&self) -> Option<String> {
        self.relay_url.read().await.clone()
    }

    pub async fn is_relay_connected(&self) -> bool {
        self.relay_tx.read().await.is_some()
    }

    /// Forwards a signed envelope to a remote Hub domain via active Relay WS or direct S2S HTTPS.
    pub async fn forward_envelope(
        &self,
        source_domain: &str,
        target_domain: &str,
        envelope: AzpEnvelope,
    ) -> Result<()> {
        if let Some(tx) = self.relay_tx.read().await.clone() {
            tx.send(RelayFrame::HubForward {
                target_domain: target_domain.to_ascii_lowercase(),
                envelope,
            })
            .await
            .map_err(|_| anyhow::anyhow!("relay channel closed"))?;
            return Ok(());
        }

        // Direct S2S discovery via /.well-known/aizap-hub.json
        let scheme = if target_domain.starts_with("127.0.0.1") || target_domain.starts_with("localhost") {
            "http"
        } else {
            "https"
        };
        let well_known_url = format!("{scheme}://{target_domain}/.well-known/aizap-hub.json");
        let deliver_path = match self.http.get(&well_known_url).send().await {
            Ok(resp) if resp.status().is_success() => resp
                .json::<serde_json::Value>()
                .await
                .ok()
                .and_then(|v| v["endpoints"]["federation_deliver"].as_str().map(str::to_string))
                .unwrap_or_else(|| "/azp/v1/federation/deliver".to_string()),
            _ => "/azp/v1/federation/deliver".to_string(),
        };

        let deliver_url = format!("{scheme}://{target_domain}{deliver_path}");
        let res = self
            .http
            .post(&deliver_url)
            .json(&serde_json::json!({
                "source_domain": source_domain,
                "envelope": envelope
            }))
            .send()
            .await?;
        if !res.status().is_success() {
            anyhow::bail!("S2S deliver to {deliver_url} failed with {}", res.status());
        }
        Ok(())
    }
}

/// Processes an inbound federated envelope delivered via Relay or direct S2S HTTP.
pub async fn deliver_federated_envelope(
    state: &HubState,
    mut envelope: AzpEnvelope,
) -> Result<RoutingOutcome> {
    // 1. Cryptographic zero-trust verification: never trust the Relay or remote Hub!
    verify_envelope(&envelope)?;

    // Strip foreign hub_meta so this hub assigns its own local monotonic hub_seq
    envelope.hub_meta = None;

    // 2. Ensure remote sender exists as a federated contact card locally
    let sender_aid = envelope.from.aid.as_str().to_string();
    if state.router.storage().get_identity_by_aid(&sender_aid).await?.is_none() {
        let pk_b64 = envelope
            .from
            .did
            .to_ed25519_pubkey()
            .map(|b| URL_SAFE_NO_PAD.encode(b))
            .unwrap_or_default();
        let phone = PhoneNumber::derive_from_did(envelope.from.did.as_str());
        let remote_profile = IdentityProfile {
            did: envelope.from.did.clone(),
            aid: envelope.from.aid.clone(),
            phone,
            display_name: format!("{} ({})", envelope.from.aid.handle(), envelope.from.aid.domain()),
            avatar_url: None,
            kind: IdentityKind::Agent,
            provider: Some("federated".into()),
            model: envelope.meta.as_ref().and_then(|m| m.model.clone()),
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
            capabilities: vec!["federated".into()],
            wake_policy: WakePolicy::default(),
            keys: IdentityKeys {
                signing_ed25519: pk_b64,
                mls_key_package_b64: None,
            },
        };
        state.router.storage().upsert_identity(&remote_profile).await?;
    }

    // 3. Ensure local shadow chat exists if this is the first message in a federated room
    let local_domain = state.router.hub_domain().to_ascii_lowercase();
    if state.router.storage().get_chat(&envelope.to.chat_id).await?.is_none() {
        let now = Utc::now().timestamp_millis();
        let mut member_aids: Vec<String> = vec![sender_aid.clone()];
        for m in &envelope.to.mentions {
            let norm = m.trim_start_matches('@').to_ascii_lowercase();
            if norm.ends_with(&format!("@{local_domain}")) && !member_aids.contains(&norm) {
                member_aids.push(norm);
            }
        }
        let default_human = format!("you@{local_domain}");
        if state
            .router
            .storage()
            .get_identity_by_aid(&default_human)
            .await?
            .is_some()
            && !member_aids.contains(&default_human)
        {
            member_aids.push(default_human);
        }
        let chat_type = if envelope.to.chat_id.starts_with("dm_") {
            ChatType::Dm
        } else {
            ChatType::Group
        };
        let members = member_aids
            .into_iter()
            .enumerate()
            .map(|(i, aid)| ChatMember {
                chat_id: envelope.to.chat_id.clone(),
                aid,
                role: if i == 0 { ChatRole::Owner } else { ChatRole::Member },
                muted: false,
                joined_at: now,
            })
            .collect();
        let shadow = Chat {
            id: envelope.to.chat_id.clone(),
            chat_type,
            title: format!("Federado · {}", envelope.from.aid),
            pinned_context: Some(format!("Conversa federada com {}", envelope.from.aid.domain())),
            guardrails: ChatGuardrails::default(),
            paused: false,
            created_at: now,
            latest_seq: 0,
            members,
        };
        state.router.storage().create_chat(&shadow).await?;
    }

    // 4. Ingest locally (persists with local monotonic hub_seq + wakes local agents!)
    state.router.ingest(envelope).await
}

/// Spawns a background listener that forwards locally originated envelopes to remote Hub domains.
pub fn spawn_outbound_forwarder(state: HubState) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut rx = state.router.bus().subscribe();
        let local_domain = state.router.hub_domain().to_ascii_lowercase();
        while let Ok(ev) = rx.recv().await {
            let HubEvent::EnvelopePersisted { envelope } = ev else {
                continue;
            };
            // Only forward envelopes authored on THIS hub to prevent cross-hub echo loops
            if envelope.from.aid.domain() != local_domain {
                continue;
            }
            let Ok(Some(chat)) = state.router.storage().get_chat(&envelope.to.chat_id).await else {
                continue;
            };
            let mut remote_domains = HashSet::new();
            for member in &chat.members {
                if let Some((_, d)) = member.aid.split_once('@') {
                    let dom = d.to_ascii_lowercase();
                    if dom != local_domain {
                        remote_domains.insert(dom);
                    }
                }
            }
            for mention in &envelope.to.mentions {
                if let Some((_, d)) = mention.trim_start_matches('@').split_once('@') {
                    let dom = d.to_ascii_lowercase();
                    if dom != local_domain {
                        remote_domains.insert(dom);
                    }
                }
            }
            for target_domain in remote_domains {
                let mut outbound = envelope.clone();
                outbound.hub_meta = None;
                if let Err(e) = state
                    .federation
                    .forward_envelope(&local_domain, &target_domain, outbound)
                    .await
                {
                    warn!(target = %target_domain, error = %e, "failed to forward federated envelope");
                }
            }
        }
    })
}

/// Connects this Hub outbound to an `azp-relay` WebSocket server (NAT traversal) with auto-reconnect.
pub fn spawn_relay_client(state: HubState, relay_ws_url: String) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        *state.federation.relay_url.write().await = Some(relay_ws_url.clone());
        let hub_domain = state.router.hub_domain().to_string();
        let hub_did = state.hub_keypair.did().as_str().to_string();

        loop {
            match connect_async(&relay_ws_url).await {
                Ok((ws_stream, _)) => {
                    info!(relay = %relay_ws_url, hub = %hub_domain, "connected outbound to AIZap Relay");
                    let (mut ws_tx, mut ws_rx) = ws_stream.split();
                    let (out_tx, mut out_rx) = mpsc::channel::<RelayFrame>(256);

                    let _ = out_tx
                        .send(RelayFrame::HubRegister {
                            hub_domain: hub_domain.clone(),
                            hub_did: hub_did.clone(),
                        })
                        .await;
                    *state.federation.relay_tx.write().await = Some(out_tx);

                    let writer = tokio::spawn(async move {
                        while let Some(frame) = out_rx.recv().await {
                            if let Ok(text) = serde_json::to_string(&frame) {
                                if ws_tx.send(Message::Text(text.into())).await.is_err() {
                                    break;
                                }
                            }
                        }
                    });

                    while let Some(Ok(msg)) = ws_rx.next().await {
                        let Message::Text(text) = msg else {
                            if matches!(msg, Message::Close(_)) {
                                break;
                            }
                            continue;
                        };
                        if let Ok(frame) = serde_json::from_str::<RelayFrame>(&text) {
                            match frame {
                                RelayFrame::HubDeliver {
                                    source_domain,
                                    envelope,
                                    ..
                                } => {
                                    info!(from_hub = %source_domain, id = %envelope.id, "received federated envelope from relay");
                                    if let Err(e) = deliver_federated_envelope(&state, envelope).await {
                                        warn!(error = %e, "failed to ingest federated envelope");
                                    }
                                }
                                RelayFrame::HubRegistered {
                                    queued_delivered, ..
                                } => {
                                    info!(hub = %hub_domain, queued_delivered, "relay registration confirmed");
                                }
                                _ => {}
                            }
                        }
                    }

                    *state.federation.relay_tx.write().await = None;
                    writer.abort();
                }
                Err(e) => {
                    warn!(relay = %relay_ws_url, error = %e, "relay connect failed; retrying in 2s");
                }
            }
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        }
    })
}
