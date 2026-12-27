use thiserror::Error;

#[derive(Debug, Error)]
pub enum AzpError {
    #[error("invalid AID '{0}': expected <handle>@<domain>")]
    InvalidAid(String),

    #[error("invalid DID '{0}': expected did:key:z... or did:web:...")]
    InvalidDid(String),

    #[error("invalid AIZap phone number '{0}': expected +AI-XXXX-XXXX with valid Mod-97 checksum")]
    InvalidPhoneNumber(String),

    #[error("invalid contact URI '{0}'")]
    InvalidContactUri(String),

    #[error("unsupported AZP version '{0}'")]
    UnsupportedVersion(String),

    #[error("unsupported signing algorithm '{0}'")]
    UnsupportedSignatureAlg(String),

    #[error("signature verification failed: {0}")]
    SignatureInvalid(String),

    #[error("canonicalization failed: {0}")]
    CanonicalizationError(String),

    #[error("serialization error: {0}")]
    SerializationError(#[from] serde_json::Error),

    #[error("key error: {0}")]
    KeyError(String),
}
