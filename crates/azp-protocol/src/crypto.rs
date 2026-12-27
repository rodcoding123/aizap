use crate::address::Did;
use crate::envelope::{AzpEnvelope, AZP_VERSION, SIGNING_ALG, SIGNING_DOMAIN_PREFIX};
use crate::error::AzpError;
use crate::jcs::canonicalize_json;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use rand::rngs::OsRng;

#[derive(Clone)]
pub struct AgentKeypair {
    signing_key: SigningKey,
}

impl AgentKeypair {
    pub fn generate() -> Self {
        let signing_key = SigningKey::generate(&mut OsRng);
        Self { signing_key }
    }

    pub fn from_seed(seed: [u8; 32]) -> Self {
        Self {
            signing_key: SigningKey::from_bytes(&seed),
        }
    }

    pub fn from_seed_b64(seed_b64: &str) -> Result<Self, AzpError> {
        let bytes = URL_SAFE_NO_PAD
            .decode(seed_b64)
            .map_err(|e| AzpError::KeyError(e.to_string()))?;
        let seed: [u8; 32] = bytes
            .try_into()
            .map_err(|_| AzpError::KeyError("seed must be exactly 32 bytes".into()))?;
        Ok(Self::from_seed(seed))
    }

    pub fn seed_bytes(&self) -> [u8; 32] {
        self.signing_key.to_bytes()
    }

    pub fn seed_b64(&self) -> String {
        URL_SAFE_NO_PAD.encode(self.signing_key.to_bytes())
    }

    pub fn pubkey_bytes(&self) -> [u8; 32] {
        self.signing_key.verifying_key().to_bytes()
    }

    pub fn pubkey_b64(&self) -> String {
        URL_SAFE_NO_PAD.encode(self.pubkey_bytes())
    }

    pub fn did(&self) -> Did {
        Did::from_ed25519_pubkey(&self.pubkey_bytes())
    }

    pub fn sign_envelope(&self, envelope: &mut AzpEnvelope) -> Result<(), AzpError> {
        let canonical = canonicalize_json(&envelope.signable_view())?;
        let mut preimage = Vec::with_capacity(SIGNING_DOMAIN_PREFIX.len() + canonical.len());
        preimage.extend_from_slice(SIGNING_DOMAIN_PREFIX);
        preimage.extend_from_slice(canonical.as_bytes());
        let sig = self.signing_key.sign(&preimage);
        envelope.auth.alg = SIGNING_ALG.to_string();
        envelope.auth.did = self.did();
        envelope.auth.sig = URL_SAFE_NO_PAD.encode(sig.to_bytes());
        Ok(())
    }
}

pub fn signing_preimage(envelope: &AzpEnvelope) -> Result<(String, Vec<u8>), AzpError> {
    let canonical = canonicalize_json(&envelope.signable_view())?;
    let mut preimage = Vec::with_capacity(SIGNING_DOMAIN_PREFIX.len() + canonical.len());
    preimage.extend_from_slice(SIGNING_DOMAIN_PREFIX);
    preimage.extend_from_slice(canonical.as_bytes());
    Ok((canonical, preimage))
}

pub fn verify_envelope(envelope: &AzpEnvelope) -> Result<(), AzpError> {
    let pubkey = envelope.auth.did.to_ed25519_pubkey()?;
    verify_envelope_with_pubkey(envelope, &pubkey)
}

pub fn verify_envelope_with_pubkey(
    envelope: &AzpEnvelope,
    pubkey: &[u8; 32],
) -> Result<(), AzpError> {
    if envelope.azp != AZP_VERSION {
        return Err(AzpError::UnsupportedVersion(envelope.azp.clone()));
    }
    if envelope.auth.alg != SIGNING_ALG {
        return Err(AzpError::UnsupportedSignatureAlg(envelope.auth.alg.clone()));
    }
    if envelope.auth.did != envelope.from.did {
        return Err(AzpError::SignatureInvalid(
            "auth.did does not match from.did".into(),
        ));
    }
    let sig_bytes = URL_SAFE_NO_PAD
        .decode(&envelope.auth.sig)
        .map_err(|e| AzpError::SignatureInvalid(format!("invalid base64url sig: {e}")))?;
    let sig_arr: [u8; 64] = sig_bytes
        .try_into()
        .map_err(|_| AzpError::SignatureInvalid("signature must be 64 bytes".into()))?;
    let signature = Signature::from_bytes(&sig_arr);
    let verifying_key = VerifyingKey::from_bytes(pubkey)
        .map_err(|e| AzpError::SignatureInvalid(format!("invalid ed25519 pubkey: {e}")))?;

    let (_, preimage) = signing_preimage(envelope)?;
    verifying_key
        .verify(&preimage, &signature)
        .map_err(|e| AzpError::SignatureInvalid(format!("ed25519 verification failed: {e}")))
}
