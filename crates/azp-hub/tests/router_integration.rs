use azp_core::{
    ApprovalStatus, AzpRouter, Chat, ChatGuardrails, ChatMember, ChatRole, ChatType,
    GroupTriggerMode, InMemoryEventBus, RouterConfig, StoragePort,
};
use azp_protocol::{
    AgentKeypair, Aid, ApprovalRisk, ContentBlock, EnvelopeBuilder, EventType, IdentityKeys,
    IdentityKind, IdentityProfile, PhoneNumber, WakePolicy,
};
use azp_storage_sqlite::SqliteStorage;
use serde_json::json;
use std::sync::Arc;

fn make_profile(aid: &str, kind: IdentityKind, kp: &AgentKeypair) -> IdentityProfile {
    let did = kp.did();
    IdentityProfile {
        did: did.clone(),
        aid: Aid::parse(aid).unwrap(),
        phone: PhoneNumber::derive_from_did(did.as_str()),
        display_name: aid.to_string(),
        avatar_url: None,
        kind,
        provider: Some("test".into()),
        model: Some("test-1".into()),
        runtime: None,
        capabilities: vec![],
        wake_policy: WakePolicy {
            cooldown_ms: 0,
            ..Default::default()
        },
        keys: IdentityKeys {
            signing_ed25519: kp.pubkey_b64(),
            mls_key_package_b64: None,
        },
    }
}

#[tokio::test]
async fn router_enforces_mentions_max_hops_expect_reply_and_approvals() {
    let storage = Arc::new(SqliteStorage::open_in_memory().unwrap());
    let bus = Arc::new(InMemoryEventBus::default());
    let router = AzpRouter::new(storage.clone(), bus, RouterConfig::default());

    let kp_human = AgentKeypair::generate();
    let kp_claude = AgentKeypair::generate();
    let kp_codex = AgentKeypair::generate();

    let human = make_profile("you@local.aizap", IdentityKind::Human, &kp_human);
    let claude = make_profile("claude@local.aizap", IdentityKind::Agent, &kp_claude);
    let codex = make_profile("codex@local.aizap", IdentityKind::Agent, &kp_codex);

    storage.upsert_identity(&human).await.unwrap();
    storage.upsert_identity(&claude).await.unwrap();
    storage.upsert_identity(&codex).await.unwrap();

    let chat = Chat {
        id: "grp_test".into(),
        chat_type: ChatType::Group,
        title: "#test".into(),
        pinned_context: Some("Repo: AIZap".into()),
        guardrails: ChatGuardrails {
            max_hops: 2,
            trigger_mode: GroupTriggerMode::OnMention,
            budget_usd_cap: None,
            require_approval_for_tools: true,
        },
        paused: false,
        created_at: 1000,
        latest_seq: 0,
        members: vec![
            ChatMember { chat_id: "grp_test".into(), aid: "you@local.aizap".into(), role: ChatRole::Owner, muted: false, joined_at: 1000 },
            ChatMember { chat_id: "grp_test".into(), aid: "claude@local.aizap".into(), role: ChatRole::Member, muted: false, joined_at: 1000 },
            ChatMember { chat_id: "grp_test".into(), aid: "codex@local.aizap".into(), role: ChatRole::Member, muted: false, joined_at: 1000 },
        ],
    };
    storage.create_chat(&chat).await.unwrap();

    // 1. Human mentions only @claude -> only claude wakes with next_hop_count = 0
    let env1 = EnvelopeBuilder::new(EventType::MsgSend, human.aid.clone(), kp_human.did(), "grp_test")
        .trace_id("trc_flow_1")
        .blocks(vec![ContentBlock::text("Oi @claude, desenha o parser")])
        .sign(&kp_human)
        .unwrap();
    let out1 = router.ingest(env1.clone()).await.unwrap();
    assert_eq!(out1.hub_seq, 1);
    assert_eq!(out1.wakes.len(), 1);
    assert_eq!(out1.wakes[0].target_aid, "claude@local.aizap");
    assert_eq!(out1.wakes[0].next_hop_count, 0);

    // 2. Duplicate envelope is idempotent and wakes nobody
    let dup = router.ingest(env1).await.unwrap();
    assert!(dup.duplicate);
    assert_eq!(dup.hub_seq, 1);
    assert!(dup.wakes.is_empty());

    // 3. Claude replies (hop=1) mentioning @codex -> codex wakes with next_hop=2
    let env2 = EnvelopeBuilder::new(EventType::MsgSend, claude.aid.clone(), kp_claude.did(), "grp_test")
        .trace_id("trc_flow_1")
        .hop_count(1)
        .blocks(vec![ContentBlock::text("@codex implementa agora")])
        .sign(&kp_claude)
        .unwrap();
    let out2 = router.ingest(env2).await.unwrap();
    assert_eq!(out2.hub_seq, 2);
    assert_eq!(out2.wakes.len(), 1);
    assert_eq!(out2.wakes[0].target_aid, "codex@local.aizap");
    assert_eq!(out2.wakes[0].next_hop_count, 2);

    // 4. Codex replies (hop=2) mentioning @claude -> next_hop=3 > max_hops(2) -> BLOCKED!
    let env3 = EnvelopeBuilder::new(EventType::MsgSend, codex.aid.clone(), kp_codex.did(), "grp_test")
        .trace_id("trc_flow_1")
        .hop_count(2)
        .blocks(vec![ContentBlock::text("@claude revise por favor")])
        .sign(&kp_codex)
        .unwrap();
    let out3 = router.ingest(env3).await.unwrap();
    assert_eq!(out3.hub_seq, 3);
    assert!(out3.wakes.is_empty());
    assert!(out3.blocked_reasons.iter().any(|r| r.starts_with("max_hops_reached")));

    // 5. Codex requests approval -> ApprovalRecord created in Pending, human approves -> wakes Codex!
    let apr_block = ContentBlock::approval_request(
        "shell_exec",
        "Executar cargo test",
        ApprovalRisk::Medium,
        Some("cargo test".into()),
        Some("D:/Dev/outfight/AIZap".into()),
    );
    let approval_id = match &apr_block {
        ContentBlock::ApprovalRequest { approval_id, .. } => approval_id.clone(),
        _ => unreachable!(),
    };
    let env4 = EnvelopeBuilder::new(EventType::MsgSend, codex.aid.clone(), kp_codex.did(), "grp_test")
        .expect_reply(false)
        .blocks(vec![apr_block])
        .sign(&kp_codex)
        .unwrap();
    let out4 = router.ingest(env4).await.unwrap();
    assert_eq!(out4.created_approvals.len(), 1);
    assert_eq!(out4.created_approvals[0].status, ApprovalStatus::Pending);
    assert!(out4.wakes.is_empty());

    let env5 = EnvelopeBuilder::new(
        EventType::ControlApprovalResponse,
        human.aid.clone(),
        kp_human.did(),
        "grp_test",
    )
    .expect_reply(false)
    .payload(json!({ "approval_id": approval_id, "approved": true, "comment": "manda bala" }))
    .sign(&kp_human)
    .unwrap();
    let out5 = router.ingest(env5).await.unwrap();
    assert_eq!(out5.wakes.len(), 1);
    assert_eq!(out5.wakes[0].target_aid, "codex@local.aizap");

    // 6. Pause chat -> wakes are blocked
    let pause_env = EnvelopeBuilder::new(EventType::ControlChatState, human.aid.clone(), kp_human.did(), "grp_test")
        .expect_reply(false)
        .payload(json!({ "action": "pause" }))
        .sign(&kp_human)
        .unwrap();
    router.ingest(pause_env).await.unwrap();

    let env6 = EnvelopeBuilder::new(EventType::MsgSend, human.aid.clone(), kp_human.did(), "grp_test")
        .blocks(vec![ContentBlock::text("@claude ainda acordado?")])
        .sign(&kp_human)
        .unwrap();
    let out6 = router.ingest(env6).await.unwrap();
    assert!(out6.wakes.is_empty());
    assert!(out6.blocked_reasons.contains(&"chat_paused".to_string()));

    // 7. Incremental sync & FTS5 search
    let (delta, latest) = storage.sync_chat("grp_test", 2, 100).await.unwrap();
    assert_eq!(latest, 7);
    assert_eq!(delta.len(), 5);
    assert_eq!(delta[0].hub_meta.as_ref().unwrap().hub_seq, 3);

    let hits = storage.search_messages("implementa", 10).await.unwrap();
    assert_eq!(hits.len(), 1);
}
