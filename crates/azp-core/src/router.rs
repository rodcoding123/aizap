use crate::models::{
    ApprovalRecord, ApprovalStatus, Chat, ChatType, GroupTriggerMode, HubEvent, RoutingOutcome,
    WakeDispatch,
};
use crate::ports::{EventBusPort, StoragePort};
use anyhow::{anyhow, bail, Result};
use azp_protocol::{
    extract_mention_handles, verify_envelope, AzpEnvelope, ContentBlock, DmWakePolicy, EventType,
    GroupWakePolicy, HubMeta, IdentityKind, IdentityProfile, PresenceState, PresenceStatus,
};
use chrono::Utc;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, warn};

#[derive(Debug, Clone)]
pub struct RouterConfig {
    pub hub_domain: String,
    pub verify_signatures: bool,
    pub wake_context_window: u32,
    pub content_dedup_window_ms: i64,
}

impl Default for RouterConfig {
    fn default() -> Self {
        Self {
            hub_domain: "local.aizap".to_string(),
            verify_signatures: true,
            wake_context_window: 24,
            content_dedup_window_ms: 8_000,
        }
    }
}

pub struct AzpRouter {
    storage: Arc<dyn StoragePort>,
    bus: Arc<dyn EventBusPort>,
    config: RouterConfig,
    presence: RwLock<HashMap<String, PresenceState>>,
    last_wake_ts: RwLock<HashMap<(String, String), i64>>,
    recent_content_hashes: RwLock<HashMap<(String, String), (String, i64)>>,
}

impl AzpRouter {
    pub fn new(
        storage: Arc<dyn StoragePort>,
        bus: Arc<dyn EventBusPort>,
        config: RouterConfig,
    ) -> Self {
        Self {
            storage,
            bus,
            config,
            presence: RwLock::new(HashMap::new()),
            last_wake_ts: RwLock::new(HashMap::new()),
            recent_content_hashes: RwLock::new(HashMap::new()),
        }
    }

    pub fn hub_domain(&self) -> &str {
        &self.config.hub_domain
    }

    pub fn storage(&self) -> &Arc<dyn StoragePort> {
        &self.storage
    }

    pub fn bus(&self) -> &Arc<dyn EventBusPort> {
        &self.bus
    }

    pub async fn update_presence(
        &self,
        aid: impl Into<String>,
        status: PresenceStatus,
        activity: Option<String>,
    ) -> Result<PresenceState> {
        let state = PresenceState {
            aid: aid.into(),
            status,
            activity,
            updated_ts: Utc::now().timestamp_millis(),
        };
        self.presence
            .write()
            .await
            .insert(state.aid.clone(), state.clone());
        self.bus
            .publish(HubEvent::PresenceChanged {
                presence: state.clone(),
            })
            .await?;
        Ok(state)
    }

    pub async fn list_presences(&self) -> Vec<PresenceState> {
        self.presence.read().await.values().cloned().collect()
    }

    pub async fn get_presence(&self, aid: &str) -> Option<PresenceState> {
        self.presence.read().await.get(aid).cloned()
    }

    pub async fn publish_stream_chunk(
        &self,
        chat_id: String,
        from_aid: String,
        stream_id: String,
        delta: String,
        done: bool,
    ) -> Result<()> {
        self.bus
            .publish(HubEvent::StreamChunk {
                chat_id,
                from_aid,
                stream_id,
                delta,
                done,
            })
            .await
    }

    /// Ingests an AZP envelope, enforces signature & anti-loop guardrails, persists immutably
    /// with a monotonic `hub_seq`, and emits realtime/wake events.
    pub async fn ingest(&self, mut envelope: AzpEnvelope) -> Result<RoutingOutcome> {
        if self.config.verify_signatures {
            verify_envelope(&envelope).map_err(|e| anyhow!("invalid envelope signature: {e}"))?;
        }

        let chat = self
            .storage
            .get_chat(&envelope.to.chat_id)
            .await?
            .ok_or_else(|| anyhow!("chat '{}' not found", envelope.to.chat_id))?;

        let sender_aid = envelope.from.aid.as_str().to_string();
        let sender_profile = self.storage.get_identity_by_aid(&sender_aid).await?;
        if let Some(ref profile) = sender_profile {
            if profile.did != envelope.from.did {
                bail!(
                    "sender DID mismatch for '{}': expected {}, got {}",
                    sender_aid,
                    profile.did,
                    envelope.from.did
                );
            }
        }

        let now = Utc::now().timestamp_millis();

        if !envelope.event_type.is_persistent() {
            return Ok(RoutingOutcome {
                envelope,
                hub_seq: 0,
                duplicate: false,
                wakes: Vec::new(),
                blocked_reasons: Vec::new(),
                created_approvals: Vec::new(),
            });
        }

        let (hub_seq, duplicate) = self
            .storage
            .append_envelope(&envelope, &self.config.hub_domain, now)
            .await?;

        envelope.hub_meta = Some(HubMeta {
            hub_domain: self.config.hub_domain.clone(),
            hub_seq,
            received_ts: now,
        });

        if duplicate {
            debug!(envelope_id = %envelope.id, hub_seq, "duplicate envelope ignored");
            return Ok(RoutingOutcome {
                envelope,
                hub_seq,
                duplicate: true,
                wakes: Vec::new(),
                blocked_reasons: vec!["duplicate_envelope_id".into()],
                created_approvals: Vec::new(),
            });
        }

        self.bus
            .publish(HubEvent::EnvelopePersisted {
                envelope: envelope.clone(),
            })
            .await?;

        let mut wakes = Vec::new();
        let mut blocked_reasons = Vec::new();
        let mut created_approvals = Vec::new();

        match envelope.event_type {
            EventType::MsgSend => {
                // 1. Extract any approval_request blocks into first-class ApprovalRecords
                for block in &envelope.content.blocks {
                    if let ContentBlock::ApprovalRequest {
                        approval_id,
                        action,
                        summary,
                        risk,
                        command,
                        workspace,
                        ..
                    } = block
                    {
                        let rec = ApprovalRecord {
                            approval_id: approval_id.clone(),
                            chat_id: chat.id.clone(),
                            message_id: envelope.id.clone(),
                            requester_aid: sender_aid.clone(),
                            action: action.clone(),
                            summary: summary.clone(),
                            risk: *risk,
                            command: command.clone(),
                            workspace: workspace.clone(),
                            status: ApprovalStatus::Pending,
                            decided_by: None,
                            comment: None,
                            created_at: now,
                            decided_at: None,
                        };
                        self.storage.create_approval(&rec).await?;
                        self.bus
                            .publish(HubEvent::ApprovalUpdated(rec.clone()))
                            .await?;
                        created_approvals.push(rec);
                    }
                }

                // 2. Content-hash loop dedup (prevents degenerate identical message loops)
                let content_hash = hash_text(&envelope.text_summary());
                let is_content_loop = {
                    let mut map = self.recent_content_hashes.write().await;
                    let key = (chat.id.clone(), sender_aid.clone());
                    let repeated = map.get(&key).is_some_and(|(prev_hash, prev_ts)| {
                        prev_hash == &content_hash
                            && (now - *prev_ts) < self.config.content_dedup_window_ms
                    });
                    map.insert(key, (content_hash, now));
                    repeated
                };

                if is_content_loop && sender_is_agent(sender_profile.as_ref()) {
                    blocked_reasons.push("repeated_content_loop_detected".into());
                } else {
                    self.evaluate_wakes(
                        &chat,
                        &envelope,
                        sender_profile.as_ref(),
                        now,
                        &mut wakes,
                        &mut blocked_reasons,
                    )
                    .await?;
                }
            }
            EventType::MsgReceipt => {
                if let Some(payload) = &envelope.content.payload {
                    let msg_id = payload
                        .get("message_id")
                        .and_then(|v| v.as_str())
                        .or(envelope.to.target_id.as_deref());
                    let status = payload
                        .get("status")
                        .and_then(|v| v.as_str())
                        .unwrap_or("delivered");
                    if let Some(mid) = msg_id {
                        self.storage
                            .record_receipt(mid, &sender_aid, status, now)
                            .await?;
                    }
                }
            }
            EventType::ControlApprovalResponse => {
                if let Some(payload) = &envelope.content.payload {
                    let approval_id = payload
                        .get("approval_id")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default();
                    let approved = payload
                        .get("approved")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    let comment = payload.get("comment").and_then(|v| v.as_str());
                    let new_status = if approved {
                        ApprovalStatus::Approved
                    } else {
                        ApprovalStatus::Rejected
                    };
                    if let Some(resolved) = self
                        .storage
                        .resolve_approval(approval_id, new_status, &sender_aid, comment, now)
                        .await?
                    {
                        self.bus
                            .publish(HubEvent::ApprovalUpdated(resolved.clone()))
                            .await?;
                        // Wake the requesting agent so it can resume or abort gracefully
                        if !chat.paused {
                            let recent = self
                                .storage
                                .recent_envelopes(&chat.id, self.config.wake_context_window)
                                .await?;
                            let wake = WakeDispatch {
                                target_aid: resolved.requester_aid.clone(),
                                chat_id: chat.id.clone(),
                                pinned_context: chat.pinned_context.clone(),
                                trigger_envelope: envelope.clone(),
                                recent_envelopes: recent,
                                next_hop_count: 0,
                                max_hops: chat.guardrails.max_hops,
                            };
                            self.bus.publish(HubEvent::WakeRequested(wake.clone())).await?;
                            wakes.push(wake);
                        }
                    }
                }
            }
            EventType::ControlChatState => {
                if let Some(payload) = &envelope.content.payload {
                    let action = payload
                        .get("action")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default();
                    match action {
                        "pause" => {
                            if let Some(updated) =
                                self.storage.set_chat_paused(&chat.id, true).await?
                            {
                                self.bus
                                    .publish(HubEvent::ChatUpdated {
                                        chat_id: updated.id.clone(),
                                        paused: true,
                                        max_hops: updated.guardrails.max_hops,
                                    })
                                    .await?;
                                self.bus
                                    .publish(HubEvent::AbortAgent {
                                        chat_id: updated.id,
                                        target_aid: None,
                                        reason: "chat_paused_by_human".into(),
                                    })
                                    .await?;
                            }
                        }
                        "resume" => {
                            if let Some(updated) =
                                self.storage.set_chat_paused(&chat.id, false).await?
                            {
                                self.bus
                                    .publish(HubEvent::ChatUpdated {
                                        chat_id: updated.id,
                                        paused: false,
                                        max_hops: updated.guardrails.max_hops,
                                    })
                                    .await?;
                            }
                        }
                        "extend_hops" => {
                            let delta = payload
                                .get("delta")
                                .and_then(|v| v.as_u64())
                                .unwrap_or(6) as u32;
                            let mut guardrails = chat.guardrails.clone();
                            guardrails.max_hops = (guardrails.max_hops + delta).min(100);
                            if let Some(updated) = self
                                .storage
                                .update_chat_settings(&chat.id, None, None, Some(&guardrails))
                                .await?
                            {
                                self.bus
                                    .publish(HubEvent::ChatUpdated {
                                        chat_id: updated.id,
                                        paused: updated.paused,
                                        max_hops: updated.guardrails.max_hops,
                                    })
                                    .await?;
                            }
                        }
                        "abort_agent" => {
                            let target = payload
                                .get("target_aid")
                                .and_then(|v| v.as_str())
                                .map(str::to_string);
                            self.bus
                                .publish(HubEvent::AbortAgent {
                                    chat_id: chat.id.clone(),
                                    target_aid: target,
                                    reason: "aborted_by_human".into(),
                                })
                                .await?;
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }

        Ok(RoutingOutcome {
            envelope,
            hub_seq,
            duplicate: false,
            wakes,
            blocked_reasons,
            created_approvals,
        })
    }

    async fn evaluate_wakes(
        &self,
        chat: &Chat,
        envelope: &AzpEnvelope,
        sender_profile: Option<&IdentityProfile>,
        now: i64,
        wakes: &mut Vec<WakeDispatch>,
        blocked_reasons: &mut Vec<String>,
    ) -> Result<()> {
        if chat.paused {
            blocked_reasons.push("chat_paused".into());
            return Ok(());
        }

        if !envelope.routing.expect_reply {
            blocked_reasons.push("expect_reply_false".into());
            return Ok(());
        }

        let is_agent_sender = sender_is_agent(sender_profile);
        let effective_max_hops = envelope.routing.max_hops.min(chat.guardrails.max_hops);
        let next_hop_count = if is_agent_sender {
            envelope.routing.hop_count.saturating_add(1)
        } else {
            0
        };

        if is_agent_sender && next_hop_count > effective_max_hops {
            warn!(
                chat_id = %chat.id,
                trace_id = %envelope.routing.trace_id,
                next_hop_count,
                effective_max_hops,
                "anti-loop guard halted autonomous chain"
            );
            blocked_reasons.push(format!("max_hops_reached:{effective_max_hops}"));
            return Ok(());
        }

        // Budget guardrail check across trace_id
        let effective_budget = match (envelope.routing.budget_usd_cap, chat.guardrails.budget_usd_cap)
        {
            (Some(a), Some(b)) => Some(a.min(b)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        };
        if let Some(cap) = effective_budget {
            let spent = self.storage.trace_cost_usd(&envelope.routing.trace_id).await?;
            if spent >= cap {
                blocked_reasons.push(format!("budget_cap_reached:{spent:.4}/{cap:.4}"));
                return Ok(());
            }
        }

        // Collect all explicit mentions from structured `to.mentions` and markdown text
        let mut mention_set: Vec<String> = envelope
            .to
            .mentions
            .iter()
            .map(|m| m.trim_start_matches('@').to_ascii_lowercase())
            .collect();
        for m in extract_mention_handles(&envelope.text_summary()) {
            if !mention_set.contains(&m) {
                mention_set.push(m);
            }
        }

        let recent = self
            .storage
            .recent_envelopes(&chat.id, self.config.wake_context_window)
            .await?;

        let sender_aid = envelope.from.aid.as_str();

        for member in &chat.members {
            if member.aid == sender_aid || member.muted {
                continue;
            }
            let Some(profile) = self.storage.get_identity_by_aid(&member.aid).await? else {
                continue;
            };
            if profile.kind != IdentityKind::Agent {
                continue;
            }

            // Respect paused agent presence
            if let Some(p) = self.get_presence(&member.aid).await {
                if p.status == PresenceStatus::Paused {
                    blocked_reasons.push(format!("agent_paused:{}", member.aid));
                    continue;
                }
            }

            let is_mentioned = mention_set.iter().any(|m| {
                m == profile.aid.as_str()
                    || m == profile.aid.handle()
                    || m == profile.phone.as_str().to_ascii_lowercase().as_str()
            });

            let should_wake = match chat.chat_type {
                ChatType::Dm => matches!(profile.wake_policy.dm, DmWakePolicy::Always),
                ChatType::Group => match profile.wake_policy.group {
                    GroupWakePolicy::Never | GroupWakePolicy::Manual => false,
                    GroupWakePolicy::OnMention => is_mentioned,
                    GroupWakePolicy::Always => {
                        is_mentioned
                            || matches!(chat.guardrails.trigger_mode, GroupTriggerMode::Always)
                    }
                },
            };

            if !should_wake {
                continue;
            }

            // Cooldown guard per (chat_id, agent_aid)
            let cooldown_ms = profile.wake_policy.cooldown_ms as i64;
            if cooldown_ms > 0 && is_agent_sender {
                let mut wakes_map = self.last_wake_ts.write().await;
                let key = (chat.id.clone(), member.aid.clone());
                if let Some(prev) = wakes_map.get(&key) {
                    if (now - *prev) < cooldown_ms {
                        blocked_reasons.push(format!("cooldown_active:{}", member.aid));
                        continue;
                    }
                }
                wakes_map.insert(key, now);
            } else {
                self.last_wake_ts
                    .write()
                    .await
                    .insert((chat.id.clone(), member.aid.clone()), now);
            }

            let wake = WakeDispatch {
                target_aid: member.aid.clone(),
                chat_id: chat.id.clone(),
                pinned_context: chat.pinned_context.clone(),
                trigger_envelope: envelope.clone(),
                recent_envelopes: recent.clone(),
                next_hop_count,
                max_hops: effective_max_hops,
            };
            self.bus.publish(HubEvent::WakeRequested(wake.clone())).await?;
            wakes.push(wake);
        }

        Ok(())
    }
}

fn sender_is_agent(profile: Option<&IdentityProfile>) -> bool {
    matches!(profile.map(|p| p.kind), Some(IdentityKind::Agent))
}

fn hash_text(input: &str) -> String {
    let digest = Sha256::digest(input.trim().as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}
