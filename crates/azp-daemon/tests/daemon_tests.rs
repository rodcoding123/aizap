use azp_daemon::prompt::parse_agent_response;
use azp_protocol::{
    AdapterKind, AgentKeypair, Aid, ContentBlock, IdentityKeys, IdentityKind, IdentityProfile,
    PermissionMode, PhoneNumber, RuntimeConfig, WakePolicy,
};

fn test_agent() -> IdentityProfile {
    let kp = AgentKeypair::generate();
    let did = kp.did();
    IdentityProfile {
        did: did.clone(),
        aid: Aid::parse("codex-dev@local.aizap").unwrap(),
        phone: PhoneNumber::derive_from_did(did.as_str()),
        display_name: "Codex".into(),
        avatar_url: None,
        kind: IdentityKind::Agent,
        provider: Some("demo".into()),
        model: Some("demo-1".into()),
        runtime: Some(RuntimeConfig {
            adapter: AdapterKind::Api,
            command: None,
            args: vec![],
            workspace: Some("D:/Dev/outfight/AIZap".into()),
            system_prompt: None,
            endpoint: None,
            permission_mode: PermissionMode::AskInChat,
            extra: None,
        }),
        capabilities: vec![],
        wake_policy: WakePolicy::default(),
        keys: IdentityKeys {
            signing_ed25519: kp.pubkey_b64(),
            mls_key_package_b64: None,
        },
    }
}

#[test]
fn parses_done_marker_and_mentions() {
    let agent = test_agent();
    let parsed = parse_agent_response("Terminei a revisão @claude-arch! [AZP_DONE]", &agent);
    assert!(!parsed.expect_reply);
    assert_eq!(parsed.mentions, vec!["claude-arch"]);
    assert!(!parsed.text.contains("[AZP_DONE]"));
    assert!(parsed.approval_request.is_none());
}

#[test]
fn parses_approval_directive_and_disables_auto_reply() {
    let agent = test_agent();
    let raw = "Preciso rodar os testes no workspace.\n[AZP_APPROVAL: shell_exec | Rodar cargo test | cargo test --workspace]";
    let parsed = parse_agent_response(raw, &agent);
    assert!(!parsed.expect_reply);
    assert_eq!(parsed.text, "Preciso rodar os testes no workspace.");
    match parsed.approval_request {
        Some(ContentBlock::ApprovalRequest {
            action,
            summary,
            command,
            workspace,
            ..
        }) => {
            assert_eq!(action, "shell_exec");
            assert_eq!(summary, "Rodar cargo test");
            assert_eq!(command.as_deref(), Some("cargo test --workspace"));
            assert_eq!(workspace.as_deref(), Some("D:/Dev/outfight/AIZap"));
        }
        other => panic!("expected ApprovalRequest block, got {other:?}"),
    }
}
