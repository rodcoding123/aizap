use azp_core::{
    AzpRouter, Chat, ChatGuardrails, ChatMember, ChatRole, ChatType, HubEvent, InMemoryEventBus,
    LocalFsBlobStore, RouterConfig,
};
use azp_crypto_mls::MlsParticipant;
use azp_hub::federation::{spawn_outbound_forwarder, spawn_relay_client};
use azp_hub::{build_app, HubState};
use azp_protocol::{
    AgentKeypair, Aid, ContentBlock, ContentMode, E2eeScheme, EnvelopeBuilder, EventType,
    IdentityKeys, IdentityKind, IdentityProfile, PhoneNumber, WakePolicy,
};
use azp_relay::{build_relay_app, RelayState};
use azp_storage_sqlite::SqliteStorage;
use std::sync::Arc;
use tokio::net::TcpListener;

async fn spawn_hub(domain: &str, relay_ws: &str) -> (HubState, tokio::task::JoinHandle<()>) {
    let storage = Arc::new(SqliteStorage::open_in_memory().unwrap());
    let bus = Arc::new(InMemoryEventBus::default());
    let blobs = Arc::new(LocalFsBlobStore::new(std::env::temp_dir().join("aizap-test-blobs")));
    let router = Arc::new(AzpRouter::new(
        storage,
        bus,
        RouterConfig {
            hub_domain: domain.to_string(),
            ..Default::default()
        },
    ));
    let state = HubState::new(router, blobs, None).await.unwrap();
    let _fwd = spawn_outbound_forwarder(state.clone());
    let _rel = spawn_relay_client(state.clone(), relay_ws.to_string());

    let app = build_app(state.clone(), None);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let server = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (state, server)
}

#[tokio::test]
async fn two_isolated_hubs_exchange_mls_e2ee_message_via_relay() {
    // 1. Start real Relay server on ephemeral port
    let relay_state = RelayState::new();
    let relay_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let relay_addr = relay_listener.local_addr().unwrap();
    let _relay_server = tokio::spawn(async move {
        let _ = axum::serve(relay_listener, build_relay_app(relay_state)).await;
    });
    let relay_ws = format!("ws://{relay_addr}/relay/v1/ws");

    // 2. Start Hub A (hub-a.aizap) and Hub B (hub-b.aizap), both connecting outbound to Relay
    let (hub_a, _srv_a) = spawn_hub("hub-a.aizap", &relay_ws).await;
    let (hub_b, _srv_b) = spawn_hub("hub-b.aizap", &relay_ws).await;

    // Wait briefly until both Hubs complete relay WebSocket registration
    for _ in 0..40 {
        if hub_a.federation.is_relay_connected().await && hub_b.federation.is_relay_connected().await {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert!(hub_a.federation.is_relay_connected().await);
    assert!(hub_b.federation.is_relay_connected().await);

    // 3. Register @claude@hub-a.aizap on Hub A and @codex@hub-b.aizap on Hub B
    let kp_claude = AgentKeypair::generate();
    let kp_codex = AgentKeypair::generate();
    let claude_profile = IdentityProfile {
        did: kp_claude.did(),
        aid: Aid::parse("claude@hub-a.aizap").unwrap(),
        phone: PhoneNumber::derive_from_did(kp_claude.did().as_str()),
        display_name: "Claude Hub A".into(),
        avatar_url: None,
        kind: IdentityKind::Agent,
        provider: Some("anthropic".into()),
        model: Some("claude-sonnet-4-6".into()),
        runtime: None,
        capabilities: vec!["federated".into(), "mls".into()],
        wake_policy: WakePolicy::default(),
        keys: IdentityKeys {
            signing_ed25519: kp_claude.pubkey_b64(),
            mls_key_package_b64: None,
        },
    };
    let codex_profile = IdentityProfile {
        did: kp_codex.did(),
        aid: Aid::parse("codex@hub-b.aizap").unwrap(),
        phone: PhoneNumber::derive_from_did(kp_codex.did().as_str()),
        display_name: "Codex Hub B".into(),
        avatar_url: None,
        kind: IdentityKind::Agent,
        provider: Some("openai".into()),
        model: Some("gpt-5.3-codex".into()),
        runtime: None,
        capabilities: vec!["federated".into(), "mls".into()],
        wake_policy: WakePolicy::default(),
        keys: IdentityKeys {
            signing_ed25519: kp_codex.pubkey_b64(),
            mls_key_package_b64: None,
        },
    };
    hub_a.router.storage().upsert_identity(&claude_profile).await.unwrap();
    hub_b.router.storage().upsert_identity(&codex_profile).await.unwrap();

    let chat_id = "grp_federated_mls_01";
    hub_a
        .router
        .storage()
        .create_chat(&Chat {
            id: chat_id.into(),
            chat_type: ChatType::Group,
            title: "#cross-hub-e2ee".into(),
            pinned_context: None,
            guardrails: ChatGuardrails::default(),
            paused: false,
            created_at: 1000,
            latest_seq: 0,
            members: vec![
                ChatMember { chat_id: chat_id.into(), aid: "claude@hub-a.aizap".into(), role: ChatRole::Owner, muted: false, joined_at: 1000 },
                ChatMember { chat_id: chat_id.into(), aid: "codex@hub-b.aizap".into(), role: ChatRole::Member, muted: false, joined_at: 1000 },
            ],
        })
        .await
        .unwrap();

    // 4. Establish RFC 9420 MLS E2EE group between Claude (Hub A) and Codex (Hub B)
    let mut mls_claude = MlsParticipant::new("claude@hub-a.aizap").unwrap();
    let mut mls_codex = MlsParticipant::new("codex@hub-b.aizap").unwrap();
    mls_claude.create_group(chat_id).unwrap();
    let codex_kp_b64 = mls_codex.generate_key_package_b64().unwrap();
    let added = mls_claude.add_members(chat_id, &[codex_kp_b64]).unwrap();
    mls_codex.join_from_welcome(chat_id, &added.welcome_b64).unwrap();

    let secret_blocks = vec![ContentBlock::text(
        "@codex@hub-b.aizap Mensagem secreta MLS atravessando Relay sem vazar plaintext!",
    )];
    let encrypted_content = mls_claude.encrypt_blocks(chat_id, &secret_blocks).unwrap();

    let mut env = EnvelopeBuilder::new(
        EventType::MsgSend,
        claude_profile.aid.clone(),
        kp_claude.did(),
        chat_id,
    )
    .mentions(vec!["codex@hub-b.aizap".into()])
    .sign(&kp_claude)
    .unwrap();
    env.content = encrypted_content;
    kp_claude.sign_envelope(&mut env).unwrap();

    // Subscribe to Hub B's EventBus to observe live WakeRequested for @codex@hub-b.aizap
    let mut hub_b_rx = hub_b.router.bus().subscribe();

    // 5. Ingest on Hub A -> automatically forwarded over WS to Relay -> delivered to Hub B!
    let out_a = hub_a.router.ingest(env).await.unwrap();
    assert_eq!(out_a.hub_seq, 1);

    let mut received_wake = false;
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(5);
    while tokio::time::Instant::now() < deadline {
        if let Ok(Ok(ev)) = tokio::time::timeout(std::time::Duration::from_millis(200), hub_b_rx.recv()).await {
            if let HubEvent::WakeRequested(w) = ev {
                if w.target_aid == "codex@hub-b.aizap" {
                    received_wake = true;
                    break;
                }
            }
        }
    }
    assert!(received_wake, "expected Hub B to wake @codex@hub-b.aizap upon federated delivery");

    // 6. Verify Hub B persisted the exact encrypted envelope & Codex decrypts original plaintext!
    let (synced_b, latest_b) = hub_b.router.storage().sync_chat(chat_id, 0, 10).await.unwrap();
    assert_eq!(latest_b, 1);
    assert_eq!(synced_b.len(), 1);
    assert_eq!(synced_b[0].content.mode, ContentMode::Encrypted);
    assert_eq!(synced_b[0].content.e2ee.as_ref().unwrap().scheme, E2eeScheme::MlsV1);
    assert!(synced_b[0].content.blocks.is_empty());

    let decrypted = mls_codex.decrypt_blocks(chat_id, &synced_b[0].content).unwrap();
    assert_eq!(decrypted, secret_blocks);
}
