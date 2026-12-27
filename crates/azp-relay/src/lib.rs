use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use azp_protocol::{verify_envelope, AzpEnvelope, AZP_VERSION};
use chrono::Utc;
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use tokio::sync::{mpsc, RwLock};
use tower_http::cors::{Any, CorsLayer};
use tracing::{info, warn};

const MAX_QUEUED_PER_HUB: usize = 512;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "frame", rename_all = "snake_case")]
pub enum RelayFrame {
    #[serde(rename = "hub.register")]
    HubRegister {
        hub_domain: String,
        hub_did: String,
    },
    #[serde(rename = "hub.registered")]
    HubRegistered {
        hub_domain: String,
        queued_delivered: usize,
        server_ts: i64,
    },
    #[serde(rename = "hub.forward")]
    HubForward {
        target_domain: String,
        envelope: AzpEnvelope,
    },
    #[serde(rename = "hub.deliver")]
    HubDeliver {
        source_domain: String,
        target_domain: String,
        envelope: AzpEnvelope,
    },
    #[serde(rename = "relay.error")]
    Error {
        code: String,
        message: String,
    },
    Ping {
        ts: i64,
    },
    Pong {
        ts: i64,
    },
}

#[derive(Clone)]
struct ConnectedHub {
    hub_domain: String,
    hub_did: String,
    connected_at: i64,
    tx: mpsc::Sender<RelayFrame>,
}

#[derive(Clone, Default)]
pub struct RelayState {
    hubs: Arc<RwLock<HashMap<String, ConnectedHub>>>,
    offline_queues: Arc<RwLock<HashMap<String, VecDeque<RelayFrame>>>>,
}

impl RelayState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Routes an Ed25519-verified envelope to `target_domain`, queueing for store-and-forward if offline.
    pub async fn route_envelope(
        &self,
        source_domain: &str,
        target_domain: &str,
        envelope: AzpEnvelope,
    ) -> Result<&'static str, String> {
        verify_envelope(&envelope)
            .map_err(|e| format!("relay rejected envelope with invalid signature: {e}"))?;

        let target = target_domain.to_ascii_lowercase();
        let deliver = RelayFrame::HubDeliver {
            source_domain: source_domain.to_ascii_lowercase(),
            target_domain: target.clone(),
            envelope,
        };

        let tx_opt = self.hubs.read().await.get(&target).map(|h| h.tx.clone());
        if let Some(tx) = tx_opt {
            if tx.send(deliver.clone()).await.is_ok() {
                return Ok("delivered");
            }
        }

        let mut queues = self.offline_queues.write().await;
        let q = queues.entry(target).or_default();
        if q.len() >= MAX_QUEUED_PER_HUB {
            q.pop_front();
        }
        q.push_back(deliver);
        Ok("queued")
    }
}

pub fn build_relay_app(state: RelayState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    Router::new()
        .route("/health", get(health))
        .route("/relay/v1/hubs", get(list_hubs))
        .route("/relay/v1/deliver", post(http_deliver))
        .route("/relay/v1/ws", get(ws_upgrade))
        .with_state(state)
        .layer(cors)
}

async fn health(State(state): State<RelayState>) -> Json<Value> {
    let online = state.hubs.read().await.len();
    Json(json!({
        "ok": true,
        "role": "azp-relay",
        "azp": AZP_VERSION,
        "online_hubs": online,
        "ts": Utc::now().timestamp_millis(),
    }))
}

async fn list_hubs(State(state): State<RelayState>) -> Json<Value> {
    let hubs: Vec<Value> = state
        .hubs
        .read()
        .await
        .values()
        .map(|h| {
            json!({
                "hub_domain": h.hub_domain,
                "hub_did": h.hub_did,
                "connected_at": h.connected_at,
            })
        })
        .collect();
    Json(json!({ "hubs": hubs }))
}

#[derive(Debug, Deserialize)]
struct HttpDeliverReq {
    source_domain: String,
    target_domain: String,
    envelope: AzpEnvelope,
}

async fn http_deliver(
    State(state): State<RelayState>,
    Json(req): Json<HttpDeliverReq>,
) -> impl IntoResponse {
    match state
        .route_envelope(&req.source_domain, &req.target_domain, req.envelope)
        .await
    {
        Ok(status) => (StatusCode::OK, Json(json!({ "status": status }))),
        Err(msg) => (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))),
    }
}

async fn ws_upgrade(ws: WebSocketUpgrade, State(state): State<RelayState>) -> Response {
    ws.protocols(["azp-relay.v0.1+json"])
        .on_upgrade(move |socket| handle_hub_socket(socket, state))
}

async fn handle_hub_socket(socket: WebSocket, state: RelayState) {
    let (mut ws_tx, mut ws_rx) = socket.split();
    let (out_tx, mut out_rx) = mpsc::channel::<RelayFrame>(256);

    let send_task = tokio::spawn(async move {
        while let Some(frame) = out_rx.recv().await {
            if let Ok(text) = serde_json::to_string(&frame) {
                if ws_tx.send(Message::Text(text.into())).await.is_err() {
                    break;
                }
            }
        }
    });

    let mut registered_domain: Option<String> = None;

    while let Some(Ok(msg)) = ws_rx.next().await {
        let Message::Text(text) = msg else {
            if matches!(msg, Message::Close(_)) {
                break;
            }
            continue;
        };

        let frame: RelayFrame = match serde_json::from_str(&text) {
            Ok(f) => f,
            Err(e) => {
                let _ = out_tx
                    .send(RelayFrame::Error {
                        code: "invalid_frame".into(),
                        message: e.to_string(),
                    })
                    .await;
                continue;
            }
        };

        match frame {
            RelayFrame::HubRegister {
                hub_domain,
                hub_did,
            } => {
                let domain = hub_domain.to_ascii_lowercase();
                state.hubs.write().await.insert(
                    domain.clone(),
                    ConnectedHub {
                        hub_domain: domain.clone(),
                        hub_did: hub_did.clone(),
                        connected_at: Utc::now().timestamp_millis(),
                        tx: out_tx.clone(),
                    },
                );
                registered_domain = Some(domain.clone());

                // Flush store-and-forward offline queue
                let queued = state
                    .offline_queues
                    .write()
                    .await
                    .remove(&domain)
                    .unwrap_or_default();
                let count = queued.len();
                let _ = out_tx
                    .send(RelayFrame::HubRegistered {
                        hub_domain: domain.clone(),
                        queued_delivered: count,
                        server_ts: Utc::now().timestamp_millis(),
                    })
                    .await;
                for item in queued {
                    let _ = out_tx.send(item).await;
                }
                info!(hub = %domain, queued = count, "hub attached to relay");
            }
            RelayFrame::HubForward {
                target_domain,
                envelope,
            } => {
                let source = registered_domain
                    .clone()
                    .unwrap_or_else(|| envelope.from.aid.domain().to_string());
                if let Err(err) = state
                    .route_envelope(&source, &target_domain, envelope)
                    .await
                {
                    warn!(%err, "relay rejected forwarded envelope");
                    let _ = out_tx
                        .send(RelayFrame::Error {
                            code: "forward_rejected".into(),
                            message: err,
                        })
                        .await;
                }
            }
            RelayFrame::Ping { ts } => {
                let _ = out_tx.send(RelayFrame::Pong { ts }).await;
            }
            _ => {}
        }
    }

    if let Some(domain) = registered_domain {
        state.hubs.write().await.remove(&domain);
        info!(hub = %domain, "hub disconnected from relay");
    }

    send_task.abort();
}
