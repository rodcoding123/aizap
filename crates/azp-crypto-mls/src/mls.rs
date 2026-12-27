use anyhow::{anyhow, bail, Result};
use azp_protocol::{ContentBlock, ContentMode, E2eeEnvelope, E2eeScheme, EnvelopeContent};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use openmls::prelude::*;
use openmls_basic_credential::SignatureKeyPair;
use openmls_rust_crypto::OpenMlsRustCrypto;
use std::collections::HashMap;
use tls_codec::{Deserialize as TlsDeserialize, Serialize as TlsSerialize};

pub const DEFAULT_CIPHERSUITE: Ciphersuite =
    Ciphersuite::MLS_128_DHKEMX25519_CHACHA20POLY1305_SHA256_Ed25519;

pub struct MlsAddResult {
    pub commit_b64: String,
    pub welcome_b64: String,
    pub epoch: u64,
}

/// RFC 9420 MLS participant managing identity KeyPackages and E2EE group states for AZP chats.
pub struct MlsParticipant {
    aid: String,
    provider: OpenMlsRustCrypto,
    signer: SignatureKeyPair,
    credential_with_key: CredentialWithKey,
    groups: HashMap<String, MlsGroup>,
}

impl MlsParticipant {
    pub fn new(aid: impl Into<String>) -> Result<Self> {
        let aid = aid.into();
        let provider = OpenMlsRustCrypto::default();
        let credential = BasicCredential::new(aid.as_bytes().to_vec());
        let signer = SignatureKeyPair::new(DEFAULT_CIPHERSUITE.signature_algorithm())
            .map_err(|e| anyhow!("failed to generate MLS signature keypair: {e:?}"))?;
        signer
            .store(provider.storage())
            .map_err(|e| anyhow!("failed to store MLS signature keypair: {e:?}"))?;
        let credential_with_key = CredentialWithKey {
            credential: credential.into(),
            signature_key: signer.public().into(),
        };
        Ok(Self {
            aid,
            provider,
            signer,
            credential_with_key,
            groups: HashMap::new(),
        })
    }

    pub fn aid(&self) -> &str {
        &self.aid
    }

    /// Generates a fresh RFC 9420 MLS KeyPackage serialized as Base64URL (stored in `IdentityProfile.keys.mls_key_package_b64`).
    pub fn generate_key_package_b64(&self) -> Result<String> {
        let bundle = KeyPackage::builder()
            .build(
                DEFAULT_CIPHERSUITE,
                &self.provider,
                &self.signer,
                self.credential_with_key.clone(),
            )
            .map_err(|e| anyhow!("failed to build MLS KeyPackage: {e:?}"))?;
        let bytes = bundle
            .key_package()
            .tls_serialize_detached()
            .map_err(|e| anyhow!("failed to TLS-serialize KeyPackage: {e:?}"))?;
        Ok(URL_SAFE_NO_PAD.encode(bytes))
    }

    /// Creates a new MLS group bound to an AZP `chat_id`.
    pub fn create_group(&mut self, chat_id: &str) -> Result<String> {
        let config = MlsGroupCreateConfig::builder()
            .ciphersuite(DEFAULT_CIPHERSUITE)
            .use_ratchet_tree_extension(true)
            .build();
        let group = MlsGroup::new_with_group_id(
            &self.provider,
            &self.signer,
            &config,
            GroupId::from_slice(chat_id.as_bytes()),
            self.credential_with_key.clone(),
        )
        .map_err(|e| anyhow!("failed to create MLS group: {e:?}"))?;
        let gid = URL_SAFE_NO_PAD.encode(group.group_id().as_slice());
        self.groups.insert(chat_id.to_string(), group);
        Ok(gid)
    }

    /// Adds one or more peers to an existing MLS group using their serialized KeyPackages.
    pub fn add_members(&mut self, chat_id: &str, key_packages_b64: &[String]) -> Result<MlsAddResult> {
        let group = self
            .groups
            .get_mut(chat_id)
            .ok_or_else(|| anyhow!("MLS group '{chat_id}' not found"))?;

        let mut parsed = Vec::with_capacity(key_packages_b64.len());
        for b64 in key_packages_b64 {
            let raw = URL_SAFE_NO_PAD.decode(b64)?;
            let kp_in = KeyPackageIn::tls_deserialize_exact(raw.as_slice())
                .map_err(|e| anyhow!("invalid MLS KeyPackage: {e:?}"))?;
            let kp = kp_in
                .validate(self.provider.crypto(), ProtocolVersion::Mls10)
                .map_err(|e| anyhow!("KeyPackage validation failed: {e:?}"))?;
            parsed.push(kp);
        }

        let (commit, welcome, _group_info) = group
            .add_members(&self.provider, &self.signer, &parsed)
            .map_err(|e| anyhow!("MLS add_members failed: {e:?}"))?;
        group
            .merge_pending_commit(&self.provider)
            .map_err(|e| anyhow!("MLS merge_pending_commit failed: {e:?}"))?;

        let commit_bytes = commit
            .tls_serialize_detached()
            .map_err(|e| anyhow!("commit serialize error: {e:?}"))?;
        let welcome_bytes = welcome
            .tls_serialize_detached()
            .map_err(|e| anyhow!("welcome serialize error: {e:?}"))?;

        Ok(MlsAddResult {
            commit_b64: URL_SAFE_NO_PAD.encode(commit_bytes),
            welcome_b64: URL_SAFE_NO_PAD.encode(welcome_bytes),
            epoch: group.epoch().as_u64(),
        })
    }

    /// Joins an MLS group from a Welcome message produced by an existing group member.
    pub fn join_from_welcome(&mut self, chat_id: &str, welcome_b64: &str) -> Result<u64> {
        let raw = URL_SAFE_NO_PAD.decode(welcome_b64)?;
        let msg_in = MlsMessageIn::tls_deserialize_exact(raw.as_slice())
            .map_err(|e| anyhow!("invalid MLS Welcome message: {e:?}"))?;
        let welcome = match msg_in.extract() {
            MlsMessageBodyIn::Welcome(w) => w,
            _ => bail!("expected MLS Welcome message"),
        };
        let join_cfg = MlsGroupJoinConfig::builder()
            .use_ratchet_tree_extension(true)
            .build();
        let staged = StagedWelcome::new_from_welcome(&self.provider, &join_cfg, welcome, None)
            .map_err(|e| anyhow!("failed to stage MLS Welcome: {e:?}"))?;
        let group = staged
            .into_group(&self.provider)
            .map_err(|e| anyhow!("failed to enter MLS group: {e:?}"))?;
        let epoch = group.epoch().as_u64();
        self.groups.insert(chat_id.to_string(), group);
        Ok(epoch)
    }

    /// Applies an incoming MLS Commit message to advance the group epoch (e.g. when a new agent joins).
    pub fn apply_commit(&mut self, chat_id: &str, commit_b64: &str) -> Result<u64> {
        let group = self
            .groups
            .get_mut(chat_id)
            .ok_or_else(|| anyhow!("MLS group '{chat_id}' not found"))?;
        let raw = URL_SAFE_NO_PAD.decode(commit_b64)?;
        let msg_in = MlsMessageIn::tls_deserialize_exact(raw.as_slice())
            .map_err(|e| anyhow!("invalid MLS Commit: {e:?}"))?;
        let protocol_msg: ProtocolMessage = msg_in
            .try_into_protocol_message()
            .map_err(|e| anyhow!("not a protocol message: {e:?}"))?;
        let processed = group
            .process_message(&self.provider, protocol_msg)
            .map_err(|e| anyhow!("failed to process MLS commit: {e:?}"))?;
        match processed.into_content() {
            ProcessedMessageContent::StagedCommitMessage(staged) => {
                group
                    .merge_staged_commit(&self.provider, *staged)
                    .map_err(|e| anyhow!("failed to merge staged commit: {e:?}"))?;
                Ok(group.epoch().as_u64())
            }
            _ => bail!("expected StagedCommitMessage"),
        }
    }

    /// Encrypts AZP `ContentBlock`s into an `EnvelopeContent` with `mode = "encrypted"` and `scheme = "mls-v1"`.
    pub fn encrypt_blocks(&mut self, chat_id: &str, blocks: &[ContentBlock]) -> Result<EnvelopeContent> {
        let group = self
            .groups
            .get_mut(chat_id)
            .ok_or_else(|| anyhow!("MLS group '{chat_id}' not found"))?;
        let plaintext = serde_json::to_vec(blocks)?;
        let out = group
            .create_message(&self.provider, &self.signer, &plaintext)
            .map_err(|e| anyhow!("MLS encrypt failed: {e:?}"))?;
        let bytes = out
            .tls_serialize_detached()
            .map_err(|e| anyhow!("MLS message serialize failed: {e:?}"))?;
        let group_id = URL_SAFE_NO_PAD.encode(group.group_id().as_slice());
        Ok(EnvelopeContent {
            mode: ContentMode::Encrypted,
            blocks: Vec::new(),
            payload: None,
            e2ee: Some(E2eeEnvelope {
                scheme: E2eeScheme::MlsV1,
                group_id: Some(group_id),
                epoch: Some(group.epoch().as_u64()),
                ciphertext_b64: URL_SAFE_NO_PAD.encode(bytes),
            }),
        })
    }

    /// Decrypts an `mls-v1` encrypted `EnvelopeContent` back into typed AZP `ContentBlock`s.
    pub fn decrypt_blocks(&mut self, chat_id: &str, content: &EnvelopeContent) -> Result<Vec<ContentBlock>> {
        if content.mode != ContentMode::Encrypted {
            return Ok(content.blocks.clone());
        }
        let e2ee = content
            .e2ee
            .as_ref()
            .ok_or_else(|| anyhow!("encrypted content missing e2ee block"))?;
        if e2ee.scheme != E2eeScheme::MlsV1 {
            bail!("expected mls-v1 scheme, got {:?}", e2ee.scheme);
        }
        let group = self
            .groups
            .get_mut(chat_id)
            .ok_or_else(|| anyhow!("MLS group '{chat_id}' not found"))?;
        let raw = URL_SAFE_NO_PAD.decode(&e2ee.ciphertext_b64)?;
        let msg_in = MlsMessageIn::tls_deserialize_exact(raw.as_slice())
            .map_err(|e| anyhow!("invalid MLS ciphertext message: {e:?}"))?;
        let protocol_msg: ProtocolMessage = msg_in
            .try_into_protocol_message()
            .map_err(|e| anyhow!("not an MLS protocol message: {e:?}"))?;
        let processed = group
            .process_message(&self.provider, protocol_msg)
            .map_err(|e| anyhow!("MLS decryption failed: {e:?}"))?;
        match processed.into_content() {
            ProcessedMessageContent::ApplicationMessage(app) => {
                let blocks: Vec<ContentBlock> = serde_json::from_slice(&app.into_bytes())?;
                Ok(blocks)
            }
            _ => bail!("expected MLS ApplicationMessage"),
        }
    }

    pub fn epoch(&self, chat_id: &str) -> Option<u64> {
        self.groups.get(chat_id).map(|g| g.epoch().as_u64())
    }
}
