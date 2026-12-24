pub mod repository;
pub mod rpc;
pub mod storage;
pub mod verification;

use ring::digest::{SHA256, digest};
use uuid::Uuid;

pub const MAX_UPLOAD_BYTES: u64 = 100 * 1024 * 1024;
pub const MAX_DISPLAY_NAME_CHARS: usize = 160;
pub const MAX_FILENAME_CHARS: usize = 255;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanState {
    Pending,
    Clean,
    Infected,
    Error,
    ManualReview,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UploadState {
    Created,
    Uploading,
    Finalizing,
    Quarantined,
    ScanPending,
    Completed,
    Expired,
    Rejected,
    Failed,
}

impl UploadState {
    pub fn can_transition_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Created, Self::Uploading)
                | (Self::Created, Self::Expired)
                | (Self::Uploading, Self::Finalizing)
                | (Self::Uploading, Self::Expired)
                | (Self::Finalizing, Self::Quarantined)
                | (Self::Finalizing, Self::Failed)
                | (Self::Quarantined, Self::ScanPending)
                | (Self::Quarantined, Self::Failed)
                | (Self::ScanPending, Self::Completed)
                | (Self::ScanPending, Self::Rejected)
                | (Self::ScanPending, Self::Failed)
        )
    }

    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Completed | Self::Expired | Self::Rejected | Self::Failed
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewDocumentMetadata {
    pub project_id: Uuid,
    pub baseline_version: u64,
    pub document_type: i32,
    pub display_name: String,
    pub original_filename: String,
    pub declared_media_type: String,
    pub expected_size_bytes: u64,
    pub expected_sha256: Option<String>,
}

pub fn validate_new_document(input: &NewDocumentMetadata) -> Result<(), &'static str> {
    if input.baseline_version == 0 {
        return Err("baseline_version must be positive");
    }
    if !(1..=9).contains(&input.document_type) {
        return Err("document_type is unsupported");
    }
    let display_name = input.display_name.trim();
    if display_name.is_empty() || display_name.chars().count() > MAX_DISPLAY_NAME_CHARS {
        return Err("display_name length is invalid");
    }
    let filename = input.original_filename.trim();
    if filename.is_empty()
        || filename.chars().count() > MAX_FILENAME_CHARS
        || filename.contains('/')
        || filename.contains('\\')
        || filename.chars().any(char::is_control)
        || filename == "."
        || filename == ".."
    {
        return Err("original_filename is invalid");
    }
    if input.expected_size_bytes == 0 || input.expected_size_bytes > MAX_UPLOAD_BYTES {
        return Err("expected_size_bytes is outside the permitted range");
    }
    let media_type = input.declared_media_type.trim().to_ascii_lowercase();
    if !matches!(
        media_type.as_str(),
        "application/pdf" | "image/jpeg" | "image/png"
    ) {
        return Err("declared_media_type is unsupported");
    }
    if let Some(checksum) = &input.expected_sha256
        && (checksum.len() != 64
            || !checksum
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)))
    {
        return Err("expected_sha256 must be 64 lowercase hexadecimal characters");
    }
    Ok(())
}

pub fn request_fingerprint(input: &NewDocumentMetadata) -> [u8; 32] {
    let fields = [
        input.project_id.to_string(),
        input.baseline_version.to_string(),
        input.document_type.to_string(),
        input.display_name.trim().to_owned(),
        input.original_filename.trim().to_owned(),
        input.declared_media_type.trim().to_ascii_lowercase(),
        input.expected_size_bytes.to_string(),
        input.expected_sha256.clone().unwrap_or_default(),
    ];
    let mut encoded = Vec::new();
    for field in fields {
        encoded.extend_from_slice(&(field.len() as u64).to_be_bytes());
        encoded.extend_from_slice(field.as_bytes());
    }
    let hash = digest(&SHA256, &encoded);
    let mut result = [0_u8; 32];
    result.copy_from_slice(hash.as_ref());
    result
}

pub fn new_object_id() -> Uuid {
    Uuid::new_v4()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid() -> NewDocumentMetadata {
        NewDocumentMetadata {
            project_id: Uuid::new_v4(),
            baseline_version: 1,
            document_type: 1,
            display_name: "Architectural project".into(),
            original_filename: "house-plan.pdf".into(),
            declared_media_type: "application/pdf".into(),
            expected_size_bytes: 1024,
            expected_sha256: None,
        }
    }

    #[test]
    fn accepts_supported_document_metadata() {
        assert_eq!(validate_new_document(&valid()), Ok(()));
    }

    #[test]
    fn rejects_zero_or_oversized_uploads() {
        let mut input = valid();
        input.expected_size_bytes = 0;
        assert!(validate_new_document(&input).is_err());
        input.expected_size_bytes = MAX_UPLOAD_BYTES + 1;
        assert!(validate_new_document(&input).is_err());
    }

    #[test]
    fn rejects_path_like_filenames_and_unsupported_types() {
        let mut input = valid();
        input.original_filename = "../secret.pdf".into();
        assert!(validate_new_document(&input).is_err());
        input.original_filename = "payload.exe".into();
        input.declared_media_type = "application/x-msdownload".into();
        assert!(validate_new_document(&input).is_err());
    }

    #[test]
    fn checksum_must_be_lowercase_sha256_hex() {
        let mut input = valid();
        input.expected_sha256 = Some("A".repeat(64));
        assert!(validate_new_document(&input).is_err());
        input.expected_sha256 = Some("a".repeat(64));
        assert_eq!(validate_new_document(&input), Ok(()));
    }

    #[test]
    fn upload_state_machine_fails_closed() {
        assert!(UploadState::Created.can_transition_to(UploadState::Uploading));
        assert!(UploadState::ScanPending.can_transition_to(UploadState::Rejected));
        assert!(UploadState::ScanPending.can_transition_to(UploadState::Completed));
        assert!(!UploadState::Rejected.can_transition_to(UploadState::Completed));
        assert!(!UploadState::Created.can_transition_to(UploadState::Completed));
    }

    #[test]
    fn fingerprint_is_stable_and_payload_sensitive() {
        let first = valid();
        let mut changed = first.clone();
        changed.display_name.push_str(" v2");
        assert_eq!(request_fingerprint(&first), request_fingerprint(&first));
        assert_ne!(request_fingerprint(&first), request_fingerprint(&changed));
    }
}
