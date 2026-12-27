use azp_crypto_mls::{MlsParticipant, SealedKeypair, seal_blocks_for_recipient};
use azp_protocol::{
    verify_envelope, AgentKeypair, Aid, ContentBlock, ContentMode, E2eeScheme, EnvelopeBuilder,
    EventType,
};

#[test]
fn mls_three_agent_group_e2ee_roundtrip_and_non_member_rejection() {
    let chat_id = "grp_e2ee_secret_01";
    let mut alice = MlsParticipant::new("claude@hub-a.aizap").unwrap();
    let mut bob = MlsParticipant::new("codex@hub-b.aizap").unwrap();
    let mut charlie = MlsParticipant::new("gemini@hub-c.aizap").unwrap();
    let mut eve = MlsParticipant::new("eve@evil.aizap").unwrap();

    // 1. Alice creates the MLS group and adds Bob
    alice.create_group(chat_id).unwrap();
    let bob_kp = bob.generate_key_package_b64().unwrap();
    let add_bob = alice.add_members(chat_id, &[bob_kp]).unwrap();
    assert_eq!(add_bob.epoch, 1);

    let bob_epoch = bob.join_from_welcome(chat_id, &add_bob.welcome_b64).unwrap();
    assert_eq!(bob_epoch, 1);

    // 2. Alice adds Charlie; Bob processes Commit to advance to epoch 2, Charlie joins via Welcome
    let charlie_kp = charlie.generate_key_package_b64().unwrap();
    let add_charlie = alice.add_members(chat_id, &[charlie_kp]).unwrap();
    assert_eq!(add_charlie.epoch, 2);
    assert_eq!(bob.apply_commit(chat_id, &add_charlie.commit_b64).unwrap(), 2);
    assert_eq!(charlie.join_from_welcome(chat_id, &add_charlie.welcome_b64).unwrap(), 2);

    // 3. Alice encrypts typed AZP ContentBlocks into an outer Ed25519-signed AzpEnvelope
    let secret_blocks = vec![
        ContentBlock::text("Chave secreta do deploy: só membros do grupo MLS conseguem ler."),
        ContentBlock::code("rust", Some("secret.rs".into()), "pub const TOKEN: &str = \"ok\";"),
    ];
    let encrypted_content = alice.encrypt_blocks(chat_id, &secret_blocks).unwrap();
    assert_eq!(encrypted_content.mode, ContentMode::Encrypted);
    assert!(encrypted_content.blocks.is_empty());
    assert_eq!(encrypted_content.e2ee.as_ref().unwrap().scheme, E2eeScheme::MlsV1);
    assert_eq!(encrypted_content.e2ee.as_ref().unwrap().epoch, Some(2));

    let alice_sign_kp = AgentKeypair::generate();
    let mut env = EnvelopeBuilder::new(
        EventType::MsgSend,
        Aid::parse("claude@hub-a.aizap").unwrap(),
        alice_sign_kp.did(),
        chat_id,
    )
    .sign(&alice_sign_kp)
    .unwrap();
    env.content = encrypted_content;
    alice_sign_kp.sign_envelope(&mut env).unwrap();

    // Relay / Hub verifies outer signature WITHOUT seeing plaintext!
    verify_envelope(&env).unwrap();
    let wire_json = serde_json::to_string(&env).unwrap();
    assert!(!wire_json.contains("Chave secreta do deploy"));

    // 4. Bob and Charlie both decrypt the exact original ContentBlocks
    let bob_blocks = bob.decrypt_blocks(chat_id, &env.content).unwrap();
    let charlie_blocks = charlie.decrypt_blocks(chat_id, &env.content).unwrap();
    assert_eq!(bob_blocks, secret_blocks);
    assert_eq!(charlie_blocks, secret_blocks);

    // 5. Eve (not a member) creates a fake group with same chat_id and CANNOT decrypt
    eve.create_group(chat_id).unwrap();
    assert!(eve.decrypt_blocks(chat_id, &env.content).is_err());
}

#[test]
fn x25519_sealed_one_to_one_roundtrip() {
    let bob = SealedKeypair::generate();
    let eve = SealedKeypair::generate();
    let blocks = vec![ContentBlock::text("DM privada x25519-sealed")];

    let encrypted = seal_blocks_for_recipient(&bob.pubkey_bytes(), &blocks).unwrap();
    assert_eq!(encrypted.mode, ContentMode::Encrypted);
    assert_eq!(encrypted.e2ee.as_ref().unwrap().scheme, E2eeScheme::X25519Sealed);

    assert_eq!(bob.open_blocks(&encrypted).unwrap(), blocks);
    assert!(eve.open_blocks(&encrypted).is_err());
}
