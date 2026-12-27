use azp_core::{AzpRouter, InMemoryEventBus, LocalFsBlobStore, RouterConfig, StoragePort};
use azp_hub::resolver::{normalize_search, quick_send};
use azp_hub::HubState;
use azp_protocol::{
    AgentKeypair, Aid, ContentBlock, HandoffTemplate, IdentityKeys, IdentityKind, IdentityProfile,
    PhoneNumber, WakePolicy,
};
use azp_storage_sqlite::SqliteStorage;
use std::sync::Arc;
use ulid::Ulid;

fn make_person(aid: &str, name: &str, kind: IdentityKind) -> IdentityProfile {
    let kp = AgentKeypair::generate();
    let did = kp.did();
    IdentityProfile {
        did: did.clone(),
        aid: Aid::parse(aid).unwrap(),
        phone: PhoneNumber::derive_from_did(did.as_str()),
        display_name: name.to_string(),
        avatar_url: None,
        kind,
        provider: Some(if kind == IdentityKind::Human { "human" } else { "anthropic" }.into()),
        model: None,
        runtime: None,
        capabilities: vec![],
        wake_policy: WakePolicy::default(),
        keys: IdentityKeys {
            signing_ed25519: kp.pubkey_b64(),
            mls_key_package_b64: None,
        },
    }
}

#[tokio::test]
async fn natural_language_quick_send_and_handoff_to_patricia_kruschke() {
    assert_eq!(normalize_search("Patrícia Kruschke"), "patricia kruschke");
    assert_eq!(normalize_search("  João   São  "), "joao sao");

    let storage = Arc::new(SqliteStorage::open_in_memory().unwrap());
    let bus = Arc::new(InMemoryEventBus::default());
    let blobs = Arc::new(LocalFsBlobStore::new(std::env::temp_dir().join("aizap-qsend-test")));
    let router = Arc::new(AzpRouter::new(storage.clone(), bus, RouterConfig::default()));
    let state = HubState::new(router, blobs, None).await.unwrap();
    state.bootstrap_defaults(false).await.unwrap();

    let patricia = make_person("patricia@local.aizap", "Patrícia Kruschke", IdentityKind::Human);
    let joao1 = make_person("joao-silva@local.aizap", "João Silva", IdentityKind::Human);
    let joao2 = make_person("joao-souza@local.aizap", "João Souza", IdentityKind::Human);
    storage.upsert_identity(&patricia).await.unwrap();
    storage.upsert_identity(&joao1).await.unwrap();
    storage.upsert_identity(&joao2).await.unwrap();

    // 1. Accent-insensitive full name automatically creates 1:1 DM and sends Handoff block!
    let handoff = ContentBlock::Handoff {
        block_id: format!("blk_{}", Ulid::new()),
        template: HandoffTemplate::SessionHandoff,
        title: "Tela de Checkout + API v2".into(),
        project: Some("AIZap".into()),
        branch: Some("feat/checkout".into()),
        from_role: Some("Dev".into()),
        to_role: Some("UI/UX".into()),
        summary: "Integrei o endpoint de pagamento e criei os estados base.".into(),
        files_or_screens: vec!["apps/web/src/Checkout.tsx".into()],
        decisions: vec!["Usar drawer lateral em mobile".into()],
        open_questions: vec!["Qual cor usar no estado de erro 402?".into()],
        next_steps: vec!["Validar responsividade e espaçamento no Figma".into()],
        ready_prompt: Some("Revise Checkout.tsx e sugira tokens de erro/empty state.".into()),
    };

    let res = quick_send(
        &state,
        "you@local.aizap",
        "patricia kruschke",
        "Segue o handoff de hoje!",
        vec![handoff],
        true,
        6,
    )
    .await
    .unwrap();

    assert!(res.ok);
    assert_eq!(res.status, "sent");
    assert_eq!(res.created_dm, Some(true));
    assert_eq!(res.hub_seq, Some(1));
    assert_eq!(res.resolved.as_ref().unwrap().aid.as_deref(), Some("patricia@local.aizap"));

    // 2. Second message using just first name reuses the exact same DM!
    let res2 = quick_send(&state, "you@local.aizap", "patricia", "Mais um detalhe!", vec![], true, 6)
        .await
        .unwrap();
    assert!(res2.ok);
    assert_eq!(res2.created_dm, Some(false));
    assert_eq!(res2.chat_id, res.chat_id);
    assert_eq!(res2.hub_seq, Some(2));

    // 3. Ambiguous first name ("joao") refuses to guess and returns both candidates!
    let amb = quick_send(&state, "you@local.aizap", "joao", "Oi", vec![], true, 6)
        .await
        .unwrap();
    assert!(!amb.ok);
    assert_eq!(amb.status, "ambiguous");
    assert_eq!(amb.candidates.as_ref().unwrap().len(), 2);
}
