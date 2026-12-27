use crate::models::StoredBlob;
use crate::ports::BlobStorePort;
use anyhow::Result;
use async_trait::async_trait;
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use tokio::fs;
use ulid::Ulid;

pub struct LocalFsBlobStore {
    root: PathBuf,
}

impl LocalFsBlobStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn path_for_hash(&self, sha256: &str) -> PathBuf {
        let p1 = sha256.get(0..2).unwrap_or("00");
        let p2 = sha256.get(2..4).unwrap_or("00");
        self.root.join(p1).join(p2).join(sha256)
    }
}

#[async_trait]
impl BlobStorePort for LocalFsBlobStore {
    async fn put(&self, bytes: &[u8]) -> Result<StoredBlob> {
        let digest = Sha256::digest(bytes);
        let sha256 = digest.iter().map(|b| format!("{b:02x}")).collect::<String>();
        let path = self.path_for_hash(&sha256);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).await?;
        }
        if !path.exists() {
            fs::write(&path, bytes).await?;
        }
        Ok(StoredBlob {
            blob_id: format!("blb_{}", Ulid::new()),
            sha256,
            size_bytes: bytes.len() as u64,
        })
    }

    async fn get(&self, sha256: &str) -> Result<Option<Vec<u8>>> {
        if sha256.len() != 64 || !sha256.chars().all(|c| c.is_ascii_hexdigit()) {
            return Ok(None);
        }
        let path = self.path_for_hash(sha256);
        if !path.exists() {
            return Ok(None);
        }
        Ok(Some(fs::read(path).await?))
    }
}
