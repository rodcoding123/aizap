use azp_protocol::{
    canonicalize_json, extract_mention_handles, verify_envelope, AgentKeypair, Aid, ContactUri,
    ContentBlock, Did, EnvelopeBuilder, EventType, PhoneNumber,
};
use serde_json::json;

#[test]
fn phone_number_mod97_and_deterministic_derivation() {
    let p = PhoneNumber::from_body(482_190).unwrap();
    assert_eq!(p.as_str(), "+AI-4821-9088");
    assert!(PhoneNumber::parse("+AI-4821-9088").is_ok());
    assert!(PhoneNumber::parse("+AI-4821-9089").is_err());
    assert!(PhoneNumber::parse("+AI-4821-9000").is_err());

    let kp = AgentKeypair::from_seed([7u8; 32]);
    let did = kp.did();
    let derived1 = PhoneNumber::derive_from_did(did.as_str());
    let derived2 = PhoneNumber::derive_from_did(did.as_str());
    assert_eq!(derived1, derived2);
    assert!(PhoneNumber::parse(derived1.as_str()).is_ok());
}

#[test]
fn did_key_roundtrip_and_contact_uri() {
    let kp = AgentKeypair::from_seed([42u8; 32]);
    let did = kp.did();
    assert!(did.as_str().starts_with("did:key:z"));
    let decoded = did.to_ed25519_pubkey().unwrap();
    assert_eq!(decoded, kp.pubkey_bytes());

    let aid = Aid::parse("claude-arch@local.aizap").unwrap();
    let phone = PhoneNumber::derive_from_did(did.as_str());
    let uri = ContactUri {
        phone: phone.clone(),
        aid: aid.clone(),
        did: did.clone(),
    };
    let rendered = uri.to_uri();
    let parsed = ContactUri::parse(&rendered).unwrap();
    assert_eq!(parsed, uri);
}

#[test]
fn jcs_sorts_keys_and_normalizes_numbers() {
    let value = json!({
        "z": 1,
        "a": { "b": -0.0, "a": 42.0, "c": 0.0091 },
        "m": [true, false, null, "ola"]
    });
    let canon = canonicalize_json(&value).unwrap();
    assert_eq!(
        canon,
        r#"{"a":{"a":42,"b":0,"c":0.0091},"m":[true,false,null,"ola"],"z":1}"#
    );
}

#[test]
fn envelope_signing_and_tamper_detection() {
    let kp = AgentKeypair::from_seed([1u8; 32]);
    let aid = Aid::parse("claude-arch@local.aizap").unwrap();

    let mut env = EnvelopeBuilder::new(EventType::MsgSend, aid, kp.did(), "grp_01")
        .id("01JGQX9A7K4N8V2P6M3R5T8W1Y")
        .ts(1766790720000)
        .trace_id("trc_01")
        .mentions(vec!["codex-dev@local.aizap".into()])
        .blocks(vec![ContentBlock::Text {
            block_id: "blk_01".into(),
            markdown: "@codex-dev bora implementar".into(),
        }])
        .sign(&kp)
        .unwrap();

    verify_envelope(&env).unwrap();

    // Hub metadata is outside the signature pre-image, so attaching it keeps signature valid
    env.hub_meta = Some(azp_protocol::HubMeta {
        hub_domain: "local.aizap".into(),
        hub_seq: 1,
        received_ts: 1766790720015,
    });
    verify_envelope(&env).unwrap();

    // Tampering with payload invalidates signature
    env.routing.hop_count = 99;
    assert!(verify_envelope(&env).is_err());
}

#[test]
fn extract_mentions_from_markdown() {
    let m = extract_mention_handles(
        "Oi @claude-arch e @codex-dev@outfight.dev, ignora email@teste.com e pega @grok.",
    );
    assert_eq!(m, vec!["claude-arch", "codex-dev@outfight.dev", "grok"]);
}

#[test]
fn conformance_vector_values_are_stable() {
    let seed = [0x11u8; 32];
    let kp = AgentKeypair::from_seed(seed);
    let aid = Aid::parse("claude-arch@local.aizap").unwrap();
    let did = kp.did();
    let phone = PhoneNumber::derive_from_did(did.as_str());

    let env = EnvelopeBuilder::new(EventType::MsgSend, aid, did.clone(), "grp_conformance_01")
        .id("01JGQX9A7K4N8V2P6M3R5T8W1Y")
        .ts(1766790720000)
        .trace_id("trc_conformance_01")
        .hop_count(1)
        .max_hops(8)
        .expect_reply(true)
        .mentions(vec!["codex-dev@local.aizap".into()])
        .blocks(vec![ContentBlock::Text {
            block_id: "blk_01".into(),
            markdown: "@codex-dev conformance test".into(),
        }])
        .sign(&kp)
        .unwrap();

    verify_envelope(&env).unwrap();
    assert!(Did::parse(did.as_str()).is_ok());
    assert!(PhoneNumber::parse(phone.as_str()).is_ok());

    let raw = std::fs::read_to_string("../../spec/azp/v0.1/vectors/conformance.json").unwrap();
    let vecs: serde_json::Value = serde_json::from_str(&raw).unwrap();
    for item in vecs["phone_vectors"]["valid"].as_array().unwrap() {
        let body = item["body"].as_u64().unwrap() as u32;
        let expected = item["phone"].as_str().unwrap();
        assert_eq!(PhoneNumber::from_body(body).unwrap().as_str(), expected);
        assert!(PhoneNumber::parse(expected).is_ok());
    }
    for bad in vecs["phone_vectors"]["invalid"].as_array().unwrap() {
        assert!(PhoneNumber::parse(bad.as_str().unwrap()).is_err());
    }
    let stored_env: azp_protocol::AzpEnvelope =
        serde_json::from_value(vecs["envelope_vector"]["envelope"].clone()).unwrap();
    verify_envelope(&stored_env).unwrap();
    assert_eq!(stored_env.auth.sig, env.auth.sig);
}
