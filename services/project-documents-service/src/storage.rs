use std::{future::Future, pin::Pin};

use uuid::Uuid;

pub type StorageFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, StorageError>> + Send + 'a>>;

/// Opaque object key. Constructors deliberately avoid project IDs and filenames.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ObjectKey(String);

impl ObjectKey {
    pub fn quarantine(object_id: Uuid) -> Self {
        Self(format!("quarantine/{object_id}"))
    }

    pub fn clean(object_id: Uuid) -> Self {
        Self(format!("clean/{object_id}"))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadConstraints {
    pub content_type: String,
    pub max_size_bytes: u64,
    pub expires_at_unix: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresignedRequest {
    /// Bearer capability. Callers must never log or persist this value.
    pub url: String,
    pub required_headers: Vec<(String, String)>,
    pub expires_at_unix: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectHead {
    pub size_bytes: u64,
    pub media_type: Option<String>,
    pub generation: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadDisposition {
    Inline,
    Attachment,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageError {
    NotFound,
    InvalidRequest,
    IntegrityMismatch,
    AlreadyExists,
    Unavailable,
    Internal,
}

/// Provider-neutral storage boundary. Implementations must use private buckets,
/// TLS and provider-side encryption; domain code never sees SDK-specific types.
pub trait StorageAdapter: Send + Sync {
    fn presign_upload<'a>(
        &'a self,
        key: &'a ObjectKey,
        constraints: &'a UploadConstraints,
    ) -> StorageFuture<'a, PresignedRequest>;

    fn head_object<'a>(&'a self, key: &'a ObjectKey) -> StorageFuture<'a, ObjectHead>;

    fn compute_sha256<'a>(&'a self, key: &'a ObjectKey) -> StorageFuture<'a, String>;

    fn promote_quarantined_object<'a>(
        &'a self,
        source: &'a ObjectKey,
        destination: &'a ObjectKey,
        expected_sha256: &'a str,
    ) -> StorageFuture<'a, ObjectHead>;

    fn presign_download<'a>(
        &'a self,
        key: &'a ObjectKey,
        expires_at_unix: i64,
        disposition: DownloadDisposition,
    ) -> StorageFuture<'a, PresignedRequest>;

    fn delete_object<'a>(&'a self, key: &'a ObjectKey) -> StorageFuture<'a, ()>;
}

pub fn validate_upload_constraints(
    constraints: &UploadConstraints,
    now_unix: i64,
) -> Result<(), StorageError> {
    if constraints.max_size_bytes == 0
        || constraints.max_size_bytes > crate::MAX_UPLOAD_BYTES
        || constraints.expires_at_unix <= now_unix
        || constraints
            .expires_at_unix
            .checked_sub(now_unix)
            .is_none_or(|ttl| ttl > 300)
        || !matches!(
            constraints.content_type.as_str(),
            "application/pdf" | "image/jpeg" | "image/png"
        )
    {
        return Err(StorageError::InvalidRequest);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::{collections::HashMap, sync::Mutex};

    use ring::digest::{SHA256, digest};

    use super::*;

    type StoredObject = (Vec<u8>, Option<String>);

    #[derive(Default)]
    pub(crate) struct MemoryStorage {
        objects: Mutex<HashMap<String, StoredObject>>,
    }

    impl MemoryStorage {
        pub(crate) fn put(
            &self,
            key: &ObjectKey,
            bytes: Vec<u8>,
            media_type: Option<String>,
        ) {
            self.objects
                .lock()
                .expect("memory storage lock")
                .insert(key.0.clone(), (bytes, media_type));
        }
    }

    impl StorageAdapter for MemoryStorage {
        fn presign_upload<'a>(
            &'a self,
            key: &'a ObjectKey,
            constraints: &'a UploadConstraints,
        ) -> StorageFuture<'a, PresignedRequest> {
            Box::pin(async move {
                validate_upload_constraints(constraints, 0)?;
                Ok(PresignedRequest {
                    url: format!("memory://upload/{}", key.as_str()),
                    required_headers: vec![(
                        "content-type".into(),
                        constraints.content_type.clone(),
                    )],
                    expires_at_unix: constraints.expires_at_unix,
                })
            })
        }

        fn head_object<'a>(&'a self, key: &'a ObjectKey) -> StorageFuture<'a, ObjectHead> {
            Box::pin(async move {
                let objects = self.objects.lock().map_err(|_| StorageError::Internal)?;
                let (bytes, media_type) =
                    objects.get(key.as_str()).ok_or(StorageError::NotFound)?;
                Ok(ObjectHead {
                    size_bytes: bytes.len() as u64,
                    media_type: media_type.clone(),
                    generation: None,
                })
            })
        }

        fn compute_sha256<'a>(&'a self, key: &'a ObjectKey) -> StorageFuture<'a, String> {
            Box::pin(async move {
                let objects = self.objects.lock().map_err(|_| StorageError::Internal)?;
                let (bytes, _) = objects.get(key.as_str()).ok_or(StorageError::NotFound)?;
                let hash = digest(&SHA256, bytes);
                Ok(hash
                    .as_ref()
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect())
            })
        }

        fn promote_quarantined_object<'a>(
            &'a self,
            source: &'a ObjectKey,
            destination: &'a ObjectKey,
            expected_sha256: &'a str,
        ) -> StorageFuture<'a, ObjectHead> {
            Box::pin(async move {
                if !source.as_str().starts_with("quarantine/")
                    || !destination.as_str().starts_with("clean/")
                {
                    return Err(StorageError::InvalidRequest);
                }
                let mut objects = self.objects.lock().map_err(|_| StorageError::Internal)?;
                if objects.contains_key(destination.as_str()) {
                    return Err(StorageError::AlreadyExists);
                }
                let (bytes, _media_type) =
                    objects.get(source.as_str()).ok_or(StorageError::NotFound)?;
                let hash = digest(&SHA256, bytes);
                let actual: String = hash
                    .as_ref()
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect();
                if actual != expected_sha256 {
                    return Err(StorageError::IntegrityMismatch);
                }
                let object = objects
                    .remove(source.as_str())
                    .ok_or(StorageError::NotFound)?;
                let head = ObjectHead {
                    size_bytes: object.0.len() as u64,
                    media_type: object.1.clone(),
                    generation: None,
                };
                objects.insert(destination.0.clone(), object);
                Ok(head)
            })
        }

        fn presign_download<'a>(
            &'a self,
            key: &'a ObjectKey,
            expires_at_unix: i64,
            _disposition: DownloadDisposition,
        ) -> StorageFuture<'a, PresignedRequest> {
            Box::pin(async move {
                self.head_object(key).await?;
                Ok(PresignedRequest {
                    url: format!("memory://download/{}", key.as_str()),
                    required_headers: Vec::new(),
                    expires_at_unix,
                })
            })
        }

        fn delete_object<'a>(&'a self, key: &'a ObjectKey) -> StorageFuture<'a, ()> {
            Box::pin(async move {
                self.objects
                    .lock()
                    .map_err(|_| StorageError::Internal)?
                    .remove(key.as_str())
                    .ok_or(StorageError::NotFound)?;
                Ok(())
            })
        }
    }

    #[test]
    fn object_keys_are_opaque_and_zone_scoped() {
        let id = Uuid::new_v4();
        let quarantine = ObjectKey::quarantine(id);
        let clean = ObjectKey::clean(id);
        assert!(quarantine.as_str().starts_with("quarantine/"));
        assert!(clean.as_str().starts_with("clean/"));
        assert!(!quarantine.as_str().contains("project"));
    }

    #[test]
    fn upload_constraints_enforce_type_size_and_five_minute_expiry() {
        let valid = UploadConstraints {
            content_type: "application/pdf".into(),
            max_size_bytes: 1024,
            expires_at_unix: 1_300,
        };
        assert_eq!(validate_upload_constraints(&valid, 1_000), Ok(()));

        let mut invalid = valid.clone();
        invalid.expires_at_unix = 1_301;
        assert_eq!(
            validate_upload_constraints(&invalid, 1_000),
            Err(StorageError::InvalidRequest)
        );
        invalid = valid.clone();
        invalid.content_type = "application/x-msdownload".into();
        assert_eq!(
            validate_upload_constraints(&invalid, 1_000),
            Err(StorageError::InvalidRequest)
        );
    }

    #[tokio::test]
    async fn promotion_verifies_checksum_before_moving_to_clean_zone() {
        let storage = MemoryStorage::default();
        let id = Uuid::new_v4();
        let source = ObjectKey::quarantine(id);
        let destination = ObjectKey::clean(id);
        let bytes = b"%PDF-1.7 sample".to_vec();
        storage.put(&source, bytes.clone(), Some("application/pdf".into()));
        let hash = digest(&SHA256, &bytes);
        let checksum: String = hash
            .as_ref()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();

        let head = storage
            .promote_quarantined_object(&source, &destination, &checksum)
            .await
            .expect("matching checksum promotes object");
        assert_eq!(head.size_bytes, bytes.len() as u64);
        assert_eq!(
            storage.head_object(&source).await,
            Err(StorageError::NotFound)
        );
        assert_eq!(
            storage
                .head_object(&destination)
                .await
                .expect("clean object")
                .size_bytes,
            bytes.len() as u64
        );
    }

    #[tokio::test]
    async fn promotion_fails_closed_on_checksum_mismatch() {
        let storage = MemoryStorage::default();
        let id = Uuid::new_v4();
        let source = ObjectKey::quarantine(id);
        let destination = ObjectKey::clean(id);
        storage.put(&source, b"untrusted".to_vec(), None);
        assert_eq!(
            storage
                .promote_quarantined_object(&source, &destination, &"0".repeat(64))
                .await,
            Err(StorageError::IntegrityMismatch)
        );
        assert!(storage.head_object(&source).await.is_ok());
        assert_eq!(
            storage.head_object(&destination).await,
            Err(StorageError::NotFound)
        );
    }
}
