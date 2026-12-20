use crate::{MAX_UPLOAD_BYTES, storage::StorageError};

/// Verify facts obtained from the object store against the upload intent.
/// The browser's Content-Type and checksum are never treated as authoritative.
pub fn verify_uploaded_object(
    expected_size_bytes: u64,
    actual_size_bytes: u64,
    declared_media_type: &str,
    expected_sha256: Option<&str>,
    actual_sha256: &str,
    prefix: &[u8],
) -> Result<&'static str, StorageError> {
    if expected_size_bytes == 0
        || expected_size_bytes > MAX_UPLOAD_BYTES
        || actual_size_bytes != expected_size_bytes
        || actual_sha256.len() != 64
        || !actual_sha256
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(StorageError::IntegrityMismatch);
    }

    if expected_sha256.is_some_and(|expected| expected != actual_sha256) {
        return Err(StorageError::IntegrityMismatch);
    }

    let detected = detect_media_type(prefix).ok_or(StorageError::InvalidRequest)?;
    if detected != declared_media_type {
        return Err(StorageError::InvalidRequest);
    }

    Ok(detected)
}

/// Detect only the explicitly supported formats. This is a signature check,
/// not a complete parser or malware scanner; callers must still scan quarantined
/// content before promoting it to the clean namespace.
pub fn detect_media_type(prefix: &[u8]) -> Option<&'static str> {
    if prefix.starts_with(b"%PDF-") {
        Some("application/pdf")
    } else if prefix.starts_with(b"\xFF\xD8\xFF") {
        Some("image/jpeg")
    } else if prefix.starts_with(b"\x89PNG\r\n\x1A\n") {
        Some("image/png")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn detects_only_supported_file_signatures() {
        assert_eq!(detect_media_type(b"%PDF-1.7"), Some("application/pdf"));
        assert_eq!(detect_media_type(b"\xFF\xD8\xFF\xE0"), Some("image/jpeg"));
        assert_eq!(
            detect_media_type(b"\x89PNG\r\n\x1A\nrest"),
            Some("image/png")
        );
        assert_eq!(detect_media_type(b"MZ\x00\x00"), None);
        assert_eq!(detect_media_type(b""), None);
    }

    #[test]
    fn verifies_size_checksum_and_detected_type() {
        assert_eq!(
            verify_uploaded_object(8, 8, "application/pdf", Some(HASH), HASH, b"%PDF-1.7"),
            Ok("application/pdf")
        );
    }

    #[test]
    fn rejects_size_checksum_and_mime_mismatches() {
        assert_eq!(
            verify_uploaded_object(8, 7, "application/pdf", None, HASH, b"%PDF-1.7"),
            Err(StorageError::IntegrityMismatch)
        );
        assert_eq!(
            verify_uploaded_object(
                8,
                8,
                "application/pdf",
                Some(&"f".repeat(64)),
                HASH,
                b"%PDF-1.7"
            ),
            Err(StorageError::IntegrityMismatch)
        );
        assert_eq!(
            verify_uploaded_object(8, 8, "image/png", None, HASH, b"%PDF-1.7"),
            Err(StorageError::InvalidRequest)
        );
    }

    #[test]
    fn rejects_unsupported_and_oversized_objects() {
        assert_eq!(
            verify_uploaded_object(8, 8, "application/pdf", None, HASH, b"MZ"),
            Err(StorageError::InvalidRequest)
        );
        assert_eq!(
            verify_uploaded_object(
                MAX_UPLOAD_BYTES + 1,
                MAX_UPLOAD_BYTES + 1,
                "application/pdf",
                None,
                HASH,
                b"%PDF-1.7"
            ),
            Err(StorageError::IntegrityMismatch)
        );
    }
}
