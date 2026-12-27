use anyhow::{anyhow, bail, Result};
use azp_protocol::{ContentBlock, ContentMode, E2eeEnvelope, E2eeScheme, EnvelopeContent};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};
use hkdf::Hkdf;
use rand::rngs::OsRng;
use rand::RngCore;
use sha2::Sha256;
use x25519_dalek::{PublicKey, StaticSecret};

const SEALED_INFO: &[u8] = b"azp:v0.1:x25519-sealed";

pub struct SealedKeypair {
    secret: StaticSecret,
    public: PublicKey,
}

impl SealedKeypair {
    pub fn generate() -> Self {
        let secret = StaticSecret::random_from_rng(OsRng);
        let public = PublicKey::from(&secret);
        Self { secret, public }
    }

    pub fn pubkey_bytes(&self) -> [u8; 32] {
        self.public.to_bytes()
    }

    pub fn pubkey_b64(&self) -> String {
        URL_SAFE_NO_PAD.encode(self.pubkey_bytes())
    }

    pub fn open_blocks(&self, content: &EnvelopeContent) -> Result<Vec<ContentBlock>> {
        open_sealed_blocks(&self.secret, content)
    }
}

/// Zero-handshake 1:1 E2EE encryption (`x25519-sealed`): ephemeral X25519 + HKDF-SHA256 + ChaCha20Poly1305.
/// Wire payload: `ephemeral_pubkey (32B) || nonce (12B) || ciphertext`.
pub fn seal_blocks_for_recipient(
    recipient_pubkey_bytes: &[u8; 32],
    blocks: &[ContentBlock],
) -> Result<EnvelopeContent> {
    let recipient_pk = PublicKey::from(*recipient_pubkey_bytes);
    let eph_secret = StaticSecret::random_from_rng(OsRng);
    let eph_public = PublicKey::from(&eph_secret);
    let shared = eph_secret.diffie_hellman(&recipient_pk);

    let hk = Hkdf::<Sha256>::new(Some(eph_public.as_bytes()), shared.as_bytes());
    let mut aead_key = [0u8; 32];
    hk.expand(SEALED_INFO, &mut aead_key)
        .map_err(|_| anyhow!("HKDF expansion failed"))?;

    let mut nonce_bytes = [0u8; 12];
    OsRng.fill_bytes(&mut nonce_bytes);

    let cipher = ChaCha20Poly1305::new(&aead_key.into());
    let plaintext = serde_json::to_vec(blocks)?;
    let ciphertext = cipher
        .encrypt(Nonce::from_slice(&nonce_bytes), plaintext.as_ref())
        .map_err(|_| anyhow!("ChaCha20Poly1305 encryption failed"))?;

    let mut wire = Vec::with_capacity(32 + 12 + ciphertext.len());
    wire.extend_from_slice(eph_public.as_bytes());
    wire.extend_from_slice(&nonce_bytes);
    wire.extend_from_slice(&ciphertext);

    Ok(EnvelopeContent {
        mode: ContentMode::Encrypted,
        blocks: Vec::new(),
        payload: None,
        e2ee: Some(E2eeEnvelope {
            scheme: E2eeScheme::X25519Sealed,
            group_id: None,
            epoch: None,
            ciphertext_b64: URL_SAFE_NO_PAD.encode(wire),
        }),
    })
}

pub fn open_sealed_blocks(
    recipient_secret: &StaticSecret,
    content: &EnvelopeContent,
) -> Result<Vec<ContentBlock>> {
    if content.mode != ContentMode::Encrypted {
        return Ok(content.blocks.clone());
    }
    let e2ee = content
        .e2ee
        .as_ref()
        .ok_or_else(|| anyhow!("missing e2ee block"))?;
    if e2ee.scheme != E2eeScheme::X25519Sealed {
        bail!("expected x25519-sealed scheme, got {:?}", e2ee.scheme);
    }
    let wire = URL_SAFE_NO_PAD.decode(&e2ee.ciphertext_b64)?;
    if wire.len() < 44 {
        bail!("sealed ciphertext too short");
    }
    let mut eph_bytes = [0u8; 32];
    eph_bytes.copy_from_slice(&wire[0..32]);
    let eph_public = PublicKey::from(eph_bytes);
    let nonce = Nonce::from_slice(&wire[32..44]);
    let ciphertext = &wire[44..];

    let shared = recipient_secret.diffie_hellman(&eph_public);
    let hk = Hkdf::<Sha256>::new(Some(eph_public.as_bytes()), shared.as_bytes());
    let mut aead_key = [0u8; 32];
    hk.expand(SEALED_INFO, &mut aead_key)
        .map_err(|_| anyhow!("HKDF expansion failed"))?;

    let cipher = ChaCha20Poly1305::new(&aead_key.into());
    let plaintext = cipher
        .decrypt(nonce, ciphertext)
        .map_err(|_| anyhow!("decryption failed (invalid key or tampered ciphertext)"))?;
    Ok(serde_json::from_slice(&plaintext)?)
}
