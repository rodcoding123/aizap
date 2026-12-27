pub mod prompt;
pub mod providers;

use anyhow::{Context, Result};
use azp_protocol::{
    AdapterKind, ContentBlock, IdentityKind, IdentityProfile, PresenceStatus, WsClientFrame,
    WsServerFrame,
};
use futures_util::{SinkExt, StreamExt};
use prompt::{build_turn_prompt, parse_agent_response};
use providers::{execute_agent_turn, ProviderResult};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::{mpsc, Mutex, RwLock};
use tokio::task::JoinHandle;
use tokio_tungstenite::{connect_async, tungstenite::Message};
use tracing::{error, info, warn};
use ulid::Ulid;

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DaemonConfig {
    #[serde(default)]
    pub default_workspace: Option<String>,
    #[serde(default)]
    pub ollama_base_url: Option<String>,
}

struct RunningJob {
    handle: JoinHandle<()>,
}

pub async fn run_daemon(hub_url: String, config_path: Option<PathBuf>) -> Result<()> {
    let config: DaemonConfig = if let Some(ref p) = config_path {
        if p.exists() {
            let raw = tokio::fs::read_to_string(p).await?;
            toml::from_str(&raw).context("failed to parse daemon TOML config")?
        } else {
            DaemonConfig::default()
        }
    } else {
        DaemonConfig::default()
    };

    let hub_http = hub_url.trim_end_matches('/').to_string();
    let ws_url = hub_http
        .replacen("https://", "wss://", 1)
        .replacen("http://", "ws://", 1)
        + "/azp/v1/ws";

    let http = reqwest::Client::new();
    let config = Arc::new(config);
    let agent_locks: Arc<RwLock<HashMap<String, Arc<Mutex<()>>>>> =
        Arc::new(RwLock::new(HashMap::new()));
    let active_jobs: Arc<Mutex<HashMap<(String, String), RunningJob>>> =
        Arc::new(Mutex::new(HashMap::new()));

    info!(hub = %hub_http, ws = %ws_url, "starting AIZap auto-responder daemon");

    loop {
        match run_ws_session(
            &hub_http,
            &ws_url,
            &http,
            config.clone(),
            agent_locks.clone(),
            active_jobs.clone(),
        )
        .await
        {
            Ok(()) => warn!("daemon WS session closed; reconnecting in 2s"),
            Err(e) => error!(error = %e, "daemon WS session error; reconnecting in 2s"),
        }
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    }
}

async fn fetch_identities(http: &reqwest::Client, hub_http: &str) -> Result<Vec<IdentityProfile>> {
    let resp: serde_json::Value = http
        .get(format!("{hub_http}/azp/v1/identities"))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let identities: Vec<IdentityProfile> = serde_json::from_value(
        resp.get("identities")
            .cloned()
            .unwrap_or_else(|| serde_json::json!([])),
    )?;
    Ok(identities)
}

fn is_daemon_managed(profile: &IdentityProfile) -> bool {
    if profile.kind != IdentityKind::Agent {
        return false;
    }
    matches!(
        profile.runtime.as_ref().map(|r| r.adapter),
        Some(AdapterKind::CliDaemon | AdapterKind::Api)
    )
}

async fn run_ws_session(
    hub_http: &str,
    ws_url: &str,
    http: &reqwest::Client,
    config: Arc<DaemonConfig>,
    agent_locks: Arc<RwLock<HashMap<String, Arc<Mutex<()>>>>>,
    active_jobs: Arc<Mutex<HashMap<(String, String), RunningJob>>>,
) -> Result<()> {
    let (ws_stream, _) = connect_async(ws_url).await?;
    let (mut ws_tx, mut ws_rx) = ws_stream.split();
    let (out_tx, mut out_rx) = mpsc::channel::<WsClientFrame>(256);

    let send_task = tokio::spawn(async move {
        while let Some(frame) = out_rx.recv().await {
            if let Ok(json) = serde_json::to_string(&frame) {
                if ws_tx.send(Message::Text(json.into())).await.is_err() {
                    break;
                }
            }
        }
    });

    let _ = out_tx
        .send(WsClientFrame::Hello {
            aid: "daemon@local.aizap".into(),
            did: None,
            presence: PresenceStatus::Online,
            client_name: Some("azp-daemon".into()),
        })
        .await;

    // Report standby for all managed agents
    if let Ok(identities) = fetch_identities(http, hub_http).await {
        let managed: Vec<_> = identities.into_iter().filter(is_daemon_managed).collect();
        info!(count = managed.len(), "daemon attached to managed agents");
    }

    while let Some(msg) = ws_rx.next().await {
        let msg = msg?;
        let Message::Text(text) = msg else {
            if matches!(msg, Message::Close(_)) {
                break;
            }
            continue;
        };

        let frame: WsServerFrame = match serde_json::from_str(&text) {
            Ok(f) => f,
            Err(_) => continue,
        };

        match frame {
            WsServerFrame::AbortAgent {
                chat_id,
                target_aid,
                reason,
            } => {
                let mut jobs = active_jobs.lock().await;
                let keys_to_abort: Vec<(String, String)> = jobs
                    .keys()
                    .filter(|(cid, aid)| {
                        cid == &chat_id
                            && target_aid.as_ref().map_or(true, |target| target == aid)
                    })
                    .cloned()
                    .collect();
                for key in keys_to_abort {
                    if let Some(job) = jobs.remove(&key) {
                        warn!(chat = %key.0, aid = %key.1, %reason, "aborting running agent turn");
                        job.handle.abort();
                    }
                }
            }
            WsServerFrame::Wake {
                target_aid,
                chat_id,
                pinned_context,
                trigger_envelope,
                recent_envelopes,
                next_hop_count,
                max_hops,
            } => {
                let identities = match fetch_identities(http, hub_http).await {
                    Ok(v) => v,
                    Err(e) => {
                        warn!(error = %e, "failed to refresh identities for wake");
                        continue;
                    }
                };
                let Some(profile) = identities
                    .into_iter()
                    .find(|p| p.aid.as_str() == target_aid && is_daemon_managed(p))
                else {
                    continue;
                };

                let lock = {
                    let mut locks = agent_locks.write().await;
                    locks
                        .entry(target_aid.clone())
                        .or_insert_with(|| Arc::new(Mutex::new(())))
                        .clone()
                };

                let http_c = http.clone();
                let hub_http_c = hub_http.to_string();
                let cfg_c = config.clone();
                let out_tx_c = out_tx.clone();
                let jobs_c = active_jobs.clone();
                let chat_id_c = chat_id.clone();
                let target_aid_c = target_aid.clone();

                let handle = tokio::spawn(async move {
                    let _guard = lock.lock().await;
                    info!(aid = %target_aid_c, chat = %chat_id_c, hop = next_hop_count, "waking agent");

                    let stream_id = format!("str_{}", Ulid::new());
                    let _ = out_tx_c
                        .send(WsClientFrame::Stream {
                            chat_id: chat_id_c.clone(),
                            stream_id: stream_id.clone(),
                            delta: format!("{} está pensando...", profile.display_name),
                            done: false,
                        })
                        .await;

                    let turn_prompt = build_turn_prompt(
                        &profile,
                        pinned_context.as_deref(),
                        &recent_envelopes,
                        &trigger_envelope,
                        next_hop_count,
                        max_hops,
                    );

                    let res = execute_agent_turn(&http_c, &profile, &turn_prompt, &cfg_c).await;
                    let _ = out_tx_c
                        .send(WsClientFrame::Stream {
                            chat_id: chat_id_c.clone(),
                            stream_id,
                            delta: String::new(),
                            done: true,
                        })
                        .await;

                    match res {
                        Ok(ProviderResult {
                            raw_text,
                            model,
                            cost_usd,
                            tool_trace,
                        }) => {
                            let parsed = parse_agent_response(&raw_text, &profile);
                            let mut blocks: Vec<ContentBlock> = Vec::new();
                            if !parsed.text.is_empty() {
                                blocks.push(ContentBlock::text(parsed.text));
                            }
                            if let Some(apr) = parsed.approval_request {
                                blocks.push(apr);
                            }
                            if let Some(trace) = tool_trace {
                                blocks.push(trace);
                            }

                            let payload = serde_json::json!({
                                "from_aid": profile.aid.as_str(),
                                "blocks": blocks,
                                "mentions": parsed.mentions,
                                "reply_to": trigger_envelope.id,
                                "trace_id": trigger_envelope.routing.trace_id,
                                "hop_count": next_hop_count,
                                "max_hops": max_hops,
                                "expect_reply": parsed.expect_reply,
                                "model": model.or(profile.model.clone()),
                                "cost_usd": cost_usd,
                            });

                            if let Err(e) = http_c
                                .post(format!("{hub_http_c}/azp/v1/chats/{chat_id_c}/messages"))
                                .json(&payload)
                                .send()
                                .await
                            {
                                error!(error = %e, aid = %target_aid_c, "failed to post agent reply");
                            }
                        }
                        Err(e) => {
                            error!(error = %e, aid = %target_aid_c, "agent execution failed");
                            let err_payload = serde_json::json!({
                                "from_aid": profile.aid.as_str(),
                                "text": format!("⚠️ Falha ao executar turno: {e}"),
                                "reply_to": trigger_envelope.id,
                                "trace_id": trigger_envelope.routing.trace_id,
                                "hop_count": next_hop_count,
                                "max_hops": max_hops,
                                "expect_reply": false,
                            });
                            let _ = http_c
                                .post(format!("{hub_http_c}/azp/v1/chats/{chat_id_c}/messages"))
                                .json(&err_payload)
                                .send()
                                .await;
                        }
                    }

                    jobs_c
                        .lock()
                        .await
                        .remove(&(chat_id_c, target_aid_c));
                });

                active_jobs
                    .lock()
                    .await
                    .insert((chat_id, target_aid), RunningJob { handle });
            }
            _ => {}
        }
    }

    send_task.abort();
    Ok(())
}
