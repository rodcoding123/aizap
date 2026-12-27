use anyhow::Result;
use async_trait::async_trait;
use azp_core::{BlobStorePort, StoredBlob};
use object_store::aws::AmazonS3Builder;
use object_store::memory::InMemory;
use object_store::path::Path as ObjPath;
use object_store::ObjectStore;
use sha2::{Digest, Sha256};
use std::sync::Arc;
use ulid::Ulid;

#[derive(Debug, Clone)]
pub struct S3Config {
    pub bucket: String,
    pub region: String,
    pub endpoint: Option<String>,
    pub access_key_id: Option<String>,
    pub secret_access_key: Option<String>,
    pub allow_http: bool,
}

/// Cloud-native content-addressed BlobStorePort supporting AWS S3, Cloudflare R2, and MinIO.
pub struct ObjectBlobStore {
    store: Arc<dyn ObjectStore>,
    prefix: String,
}

impl ObjectBlobStore {
    pub fn from_s3(cfg: &S3Config) -> Result<Self> {
        let mut builder = AmazonS3Builder::from_env()
            .with_bucket_name(&cfg.bucket)
            .with_region(&cfg.region)
            .with_allow_http(cfg.allow_http);
        if let Some(ref ep) = cfg.endpoint {
            builder = builder.with_endpoint(ep);
        }
        if let Some(ref ak) = cfg.access_key_id {
            builder = builder.with_access_key_id(ak);
        }
        if let Some(ref sk) = cfg.secret_access_key {
            builder = builder.with_secret_access_key(sk);
        }
        let s3 = builder.build()?;
        Ok(Self {
            store: Arc::new(s3),
            prefix: "azp-blobs".to_string(),
        })
    }

    pub fn in_memory() -> Self {
        Self {
            store: Arc::new(InMemory::new()),
            prefix: "azp-blobs".to_string(),
        }
    }

    fn key_for_hash(&self, sha256: &str) -> ObjPath {
        let p1 = sha256.get(0..2).unwrap_or("00");
        let p2 = sha256.get(2..4).unwrap_or("00");
        ObjPath::from(format!("{}/{p1}/{p2}/{sha256}", self.prefix))
    }
}

#[async_trait]
impl BlobStorePort for ObjectBlobStore {
    async fn put(&self, bytes: &[u8]) -> Result<StoredBlob> {
        let digest = Sha256::digest(bytes);
        let sha256: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        let path = self.key_for_hash(&sha256);
        self.store.put(&path, bytes.to_vec().into()).await?;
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
        let path = self.key_for_hash(sha256);
        match self.store.get(&path).await {
            Ok(res) => Ok(Some(res.bytes().await?.to_vec())),
            Err(object_store::Error::NotFound { .. }) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn object_blob_store_deduplicates_by_sha256() {
        let store = ObjectBlobStore::in_memory();
        let payload = b"aizap cloud blob payload";
        let a = store.put(payload).await.unwrap();
        let b = store.put(payload).await.unwrap();
        assert_eq!(a.sha256, b.sha256);
        assert_eq!(a.size_bytes, payload.len() as u64);
        assert_eq!(store.get(&a.sha256).await.unwrap().unwrap(), payload);
        assert!(store.get(&"0".repeat(64)).await.unwrap().is_none());
    }
}
