use crate::error::AzpError;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fmt;

const ED25519_MULTICODEC_PREFIX: [u8; 2] = [0xed, 0x01];

/// Canonical federable handle: `<handle>@<domain>`
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Aid(String);

impl Aid {
    pub fn parse(input: impl AsRef<str>) -> Result<Self, AzpError> {
        let raw = input.as_ref().trim().strip_prefix("azp://").unwrap_or(input.as_ref().trim());
        let lower = raw.to_ascii_lowercase();
        let Some((handle, domain)) = lower.split_once('@') else {
            return Err(AzpError::InvalidAid(input.as_ref().to_string()));
        };
        if !is_valid_handle(handle) || !is_valid_domain(domain) {
            return Err(AzpError::InvalidAid(input.as_ref().to_string()));
        }
        Ok(Self(format!("{handle}@{domain}")))
    }

    pub fn new(handle: &str, domain: &str) -> Result<Self, AzpError> {
        Self::parse(format!("{handle}@{domain}"))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn handle(&self) -> &str {
        self.0.split_once('@').map(|(h, _)| h).unwrap_or(&self.0)
    }

    pub fn domain(&self) -> &str {
        self.0.split_once('@').map(|(_, d)| d).unwrap_or("")
    }

    pub fn to_uri(&self) -> String {
        format!("azp://{}", self.0)
    }

    pub fn mention(&self) -> String {
        format!("@{}", self.handle())
    }
}

impl fmt::Display for Aid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for Aid {
    type Error = AzpError;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(value)
    }
}

impl From<Aid> for String {
    fn from(value: Aid) -> Self {
        value.0
    }
}

fn is_valid_handle(s: &str) -> bool {
    if s.is_empty() || s.len() > 63 {
        return false;
    }
    let bytes = s.as_bytes();
    if !bytes[0].is_ascii_lowercase() && !bytes[0].is_ascii_digit() {
        return false;
    }
    bytes.iter().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-'))
}

fn is_valid_domain(s: &str) -> bool {
    if s.is_empty() || s.len() > 253 {
        return false;
    }
    let bytes = s.as_bytes();
    if !bytes[0].is_ascii_lowercase() && !bytes[0].is_ascii_digit() {
        return false;
    }
    bytes.iter().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-'))
}

/// W3C DID (`did:key:z...` for Ed25519 or `did:web:...`)
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Did(String);

impl Did {
    pub fn parse(input: impl AsRef<str>) -> Result<Self, AzpError> {
        let s = input.as_ref().trim();
        if let Some(rest) = s.strip_prefix("did:key:z") {
            let decoded = bs58::decode(rest)
                .into_vec()
                .map_err(|_| AzpError::InvalidDid(s.to_string()))?;
            if decoded.len() != 34 || decoded[0..2] != ED25519_MULTICODEC_PREFIX {
                return Err(AzpError::InvalidDid(s.to_string()));
            }
            Ok(Self(s.to_string()))
        } else if let Some(rest) = s.strip_prefix("did:web:") {
            if rest.is_empty() {
                return Err(AzpError::InvalidDid(s.to_string()));
            }
            Ok(Self(s.to_string()))
        } else {
            Err(AzpError::InvalidDid(s.to_string()))
        }
    }

    pub fn from_ed25519_pubkey(pubkey: &[u8; 32]) -> Self {
        let mut buf = [0u8; 34];
        buf[0..2].copy_from_slice(&ED25519_MULTICODEC_PREFIX);
        buf[2..34].copy_from_slice(pubkey);
        let encoded = bs58::encode(buf).into_string();
        Self(format!("did:key:z{encoded}"))
    }

    pub fn to_ed25519_pubkey(&self) -> Result<[u8; 32], AzpError> {
        let Some(rest) = self.0.strip_prefix("did:key:z") else {
            return Err(AzpError::InvalidDid(format!(
                "{} is not a did:key Ed25519 identifier",
                self.0
            )));
        };
        let decoded = bs58::decode(rest)
            .into_vec()
            .map_err(|_| AzpError::InvalidDid(self.0.clone()))?;
        if decoded.len() != 34 || decoded[0..2] != ED25519_MULTICODEC_PREFIX {
            return Err(AzpError::InvalidDid(self.0.clone()));
        }
        let mut key = [0u8; 32];
        key.copy_from_slice(&decoded[2..34]);
        Ok(key)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Did {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for Did {
    type Error = AzpError;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(value)
    }
}

impl From<Did> for String {
    fn from(value: Did) -> Self {
        value.0
    }
}

/// Dialable AIZap Phone Number: `+AI-XXXX-XXXX`
///
/// The first 6 digits are the body (`000000..=999999`) and the last 2 digits are
/// Mod-97 check digits computed as `check = 97 - ((body * 100) % 97)` (in `01..=97`),
/// guaranteeing `(full_8_digits % 97) == 0`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct PhoneNumber(String);

impl PhoneNumber {
    pub fn from_body(body: u32) -> Result<Self, AzpError> {
        if body > 999_999 {
            return Err(AzpError::InvalidPhoneNumber(body.to_string()));
        }
        let check = 97 - ((u64::from(body) * 100) % 97);
        let full = u64::from(body) * 100 + check;
        let hi = full / 10_000;
        let lo = full % 10_000;
        Ok(Self(format!("+AI-{hi:04}-{lo:04}")))
    }

    pub fn derive_from_did(did: &str) -> Self {
        let hash = Sha256::digest(did.as_bytes());
        let raw = u32::from_be_bytes([hash[0], hash[1], hash[2], hash[3]]);
        let body = (raw % 900_000) + 100_000;
        Self::from_body(body).expect("derived 6-digit body always valid")
    }

    pub fn parse(input: impl AsRef<str>) -> Result<Self, AzpError> {
        let s = input.as_ref().trim();
        let bytes = s.as_bytes();
        if bytes.len() != 13
            || &bytes[0..4] != b"+AI-"
            || bytes[8] != b'-'
            || !bytes[4..8].iter().all(|b| b.is_ascii_digit())
            || !bytes[9..13].iter().all(|b| b.is_ascii_digit())
        {
            return Err(AzpError::InvalidPhoneNumber(s.to_string()));
        }
        let digits = format!("{}{}", &s[4..8], &s[9..13]);
        let full: u64 = digits
            .parse()
            .map_err(|_| AzpError::InvalidPhoneNumber(s.to_string()))?;
        let check = full % 100;
        if check < 1 || check > 97 || full % 97 != 0 {
            return Err(AzpError::InvalidPhoneNumber(s.to_string()));
        }
        Ok(Self(s.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for PhoneNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for PhoneNumber {
    type Error = AzpError;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(value)
    }
}

impl From<PhoneNumber> for String {
    fn from(value: PhoneNumber) -> Self {
        value.0
    }
}

/// Shareable contact card URI / QR payload:
/// `aizap://contact/+AI-XXXX-XXXX?aid=<aid>&did=<did>`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContactUri {
    pub phone: PhoneNumber,
    pub aid: Aid,
    pub did: Did,
}

impl ContactUri {
    pub fn to_uri(&self) -> String {
        format!("aizap://contact/{}?aid={}&did={}", self.phone, self.aid, self.did)
    }

    pub fn parse(uri: &str) -> Result<Self, AzpError> {
        let rest = uri
            .trim()
            .strip_prefix("aizap://contact/")
            .ok_or_else(|| AzpError::InvalidContactUri(uri.to_string()))?;
        let (phone_str, query) = rest
            .split_once('?')
            .ok_or_else(|| AzpError::InvalidContactUri(uri.to_string()))?;
        let phone = PhoneNumber::parse(phone_str)?;
        let mut aid_str = None;
        let mut did_str = None;
        for part in query.split('&') {
            if let Some((k, v)) = part.split_once('=') {
                match k {
                    "aid" => aid_str = Some(v),
                    "did" => did_str = Some(v),
                    _ => {}
                }
            }
        }
        let aid = Aid::parse(aid_str.ok_or_else(|| AzpError::InvalidContactUri(uri.to_string()))?)?;
        let did = Did::parse(did_str.ok_or_else(|| AzpError::InvalidContactUri(uri.to_string()))?)?;
        Ok(Self { phone, aid, did })
    }
}
