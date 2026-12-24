use buffa::Message;
use buffa_types::google::protobuf::Timestamp;
use chrono::{DateTime, Utc};
use hausweis_proto::proto::hausweis::{
    events::v1::EventEnvelope, project_documents::v1::ProjectDocumentUploadIntentCreatedEvent,
};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::{NewDocumentMetadata, request_fingerprint, storage::ObjectKey, validate_new_document};

const UPLOAD_INTENT_TTL_SECONDS: i64 = 300;

#[derive(Debug)]
pub enum RepositoryError {
    Database(sqlx::Error),
    IdempotencyConflict,
    InvalidRequest(&'static str),
}

impl From<sqlx::Error> for RepositoryError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateDocumentCommand {
    pub actor_id: Uuid,
    pub metadata: NewDocumentMetadata,
    pub idempotency_key: String,
    pub now_unix: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatedUploadIntent {
    pub document_id: Uuid,
    pub project_id: Uuid,
    pub version: u64,
    pub baseline_version: u64,
    pub upload_intent_id: Uuid,
    pub object_id: Uuid,
    pub object_key: String,
    pub expected_size_bytes: u64,
    pub declared_media_type: String,
    pub expires_at_unix: i64,
    pub replayed: bool,
}

pub async fn create_document_with_upload_intent(
    pool: &PgPool,
    command: CreateDocumentCommand,
) -> Result<CreatedUploadIntent, RepositoryError> {
    validate_new_document(&command.metadata).map_err(RepositoryError::InvalidRequest)?;
    let key = command.idempotency_key.trim();
    if key.is_empty() || key.len() > 128 {
        return Err(RepositoryError::InvalidRequest(
            "idempotency_key must be between 1 and 128 bytes",
        ));
    }
    if command.metadata.baseline_version > i64::MAX as u64 {
        return Err(RepositoryError::InvalidRequest(
            "baseline_version is too large",
        ));
    }
    let expires_at_unix = command
        .now_unix
        .checked_add(UPLOAD_INTENT_TTL_SECONDS)
        .ok_or(RepositoryError::InvalidRequest("upload expiry overflow"))?;
    let occurred_at = DateTime::<Utc>::from_timestamp(command.now_unix, 0)
        .ok_or(RepositoryError::InvalidRequest("invalid event timestamp"))?;
    let expires_at = DateTime::<Utc>::from_timestamp(expires_at_unix, 0)
        .ok_or(RepositoryError::InvalidRequest("invalid upload expiry"))?;
    let fingerprint = request_fingerprint(&command.metadata);
    let mut tx = pool.begin().await?;

    // Serialize concurrent retries for the same actor/key before reading the
    // idempotency row. The lock is transaction-scoped and needs no lock table.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(format!("{}:{key}", command.actor_id))
        .execute(&mut *tx)
        .await?;

    if let Some(row) = sqlx::query(
        "SELECT id, document_id, project_id, target_version, baseline_version, object_id, object_key, expected_size_bytes, declared_media_type, expires_at, request_fingerprint FROM project_document_upload_intents WHERE actor_id=$1 AND idempotency_key=$2",
    )
    .bind(command.actor_id)
    .bind(key)
    .fetch_optional(&mut *tx)
    .await?
    {
        let old_fingerprint: Vec<u8> = row.try_get("request_fingerprint")?;
        if old_fingerprint.as_slice() != fingerprint {
            return Err(RepositoryError::IdempotencyConflict);
        }
        let result = upload_intent_from_row(&row, true)?;
        tx.commit().await?;
        return Ok(result);
    }

    let document_id = Uuid::new_v4();
    let upload_intent_id = Uuid::new_v4();
    let object_id = Uuid::new_v4();
    let object_key = ObjectKey::quarantine(object_id).as_str().to_owned();
    let expected_sha256 = command
        .metadata
        .expected_sha256
        .as_deref()
        .map(decode_sha256)
        .transpose()?;

    sqlx::query(
        "INSERT INTO project_documents (id, project_id, document_type, display_name, classification, state, current_version, created_by_actor_id) VALUES ($1,$2,$3,$4,1,1,1,$5)",
    )
    .bind(document_id)
    .bind(command.metadata.project_id)
    .bind(command.metadata.document_type as i16)
    .bind(command.metadata.display_name.trim())
    .bind(command.actor_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        "INSERT INTO project_document_versions (document_id, version, baseline_version, object_id, original_sha256, size_bytes, declared_media_type, original_filename, uploaded_by_actor_id) VALUES ($1,1,$2,$3,NULL,$4,$5,$6,$7)",
    )
    .bind(document_id)
    .bind(command.metadata.baseline_version as i64)
    .bind(object_id)
    .bind(command.metadata.expected_size_bytes as i64)
    .bind(command.metadata.declared_media_type.trim().to_ascii_lowercase())
    .bind(command.metadata.original_filename.trim())
    .bind(command.actor_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        "INSERT INTO project_document_version_status (document_id, version, scan_state, lifecycle_state) VALUES ($1,1,1,1)",
    )
    .bind(document_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        "INSERT INTO project_document_upload_intents (id, document_id, target_version, project_id, baseline_version, object_id, object_key, actor_id, idempotency_key, request_fingerprint, expected_size_bytes, declared_media_type, expected_sha256, state, expires_at) VALUES ($1,$2,1,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,1,$13)",
    )
    .bind(upload_intent_id)
    .bind(document_id)
    .bind(command.metadata.project_id)
    .bind(command.metadata.baseline_version as i64)
    .bind(object_id)
    .bind(&object_key)
    .bind(command.actor_id)
    .bind(key)
    .bind(fingerprint.as_slice())
    .bind(command.metadata.expected_size_bytes as i64)
    .bind(command.metadata.declared_media_type.trim().to_ascii_lowercase())
    .bind(expected_sha256)
    .bind(expires_at)
    .execute(&mut *tx)
    .await?;

    let event_payload = ProjectDocumentUploadIntentCreatedEvent {
        document_id: document_id.to_string(),
        project_id: command.metadata.project_id.to_string(),
        actor_id: command.actor_id.to_string(),
        version: 1,
        baseline_version: command.metadata.baseline_version,
        upload_intent_id: upload_intent_id.to_string(),
        object_id: object_id.to_string(),
        expected_size_bytes: command.metadata.expected_size_bytes,
        declared_media_type: command
            .metadata
            .declared_media_type
            .trim()
            .to_ascii_lowercase(),
        expires_at: Some(Timestamp::from_unix_secs(expires_at_unix)).into(),
        ..Default::default()
    }
    .encode_to_vec();
    let event_id = Uuid::new_v4();
    let envelope = EventEnvelope {
        event_id: event_id.to_string(),
        event_type: "project_document.upload_intent_created".into(),
        event_version: 1,
        occurred_at: Some(Timestamp::from_unix_secs(command.now_unix)).into(),
        producer: "project-documents-service".into(),
        subject_type: "project_document".into(),
        subject_id: document_id.to_string(),
        correlation_id: event_id.to_string(),
        causation_id: event_id.to_string(),
        payload: event_payload,
        ..Default::default()
    }
    .encode_to_vec();

    sqlx::query(
        "INSERT INTO project_document_audit_events (id, project_id, document_id, actor_id, action, occurred_at, metadata) VALUES ($1,$2,$3,$4,'project_document.upload_intent_created',$5,$6)",
    )
    .bind(Uuid::new_v4())
    .bind(command.metadata.project_id)
    .bind(document_id)
    .bind(command.actor_id)
    .bind(occurred_at)
    .bind(&envelope)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        "INSERT INTO project_document_outbox_events (id, aggregate_id, aggregate_version, event_type, event_version, payload, occurred_at) VALUES ($1,$2,1,'project_document.upload_intent_created',1,$3,$4)",
    )
    .bind(event_id)
    .bind(document_id)
    .bind(&envelope)
    .bind(occurred_at)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(CreatedUploadIntent {
        document_id,
        project_id: command.metadata.project_id,
        version: 1,
        baseline_version: command.metadata.baseline_version,
        upload_intent_id,
        object_id,
        object_key,
        expected_size_bytes: command.metadata.expected_size_bytes,
        declared_media_type: command
            .metadata
            .declared_media_type
            .trim()
            .to_ascii_lowercase(),
        expires_at_unix,
        replayed: false,
    })
}

fn upload_intent_from_row(
    row: &sqlx::postgres::PgRow,
    replayed: bool,
) -> Result<CreatedUploadIntent, RepositoryError> {
    let expires_at: DateTime<Utc> = row.try_get("expires_at")?;
    let version: i64 = row.try_get("target_version")?;
    let baseline_version: i64 = row.try_get("baseline_version")?;
    let expected_size_bytes: i64 = row.try_get("expected_size_bytes")?;
    Ok(CreatedUploadIntent {
        upload_intent_id: row.try_get("id")?,
        document_id: row.try_get("document_id")?,
        project_id: row.try_get("project_id")?,
        version: version as u64,
        baseline_version: baseline_version as u64,
        object_id: row.try_get("object_id")?,
        object_key: row.try_get("object_key")?,
        expected_size_bytes: expected_size_bytes as u64,
        declared_media_type: row.try_get("declared_media_type")?,
        expires_at_unix: expires_at.timestamp(),
        replayed,
    })
}

fn decode_sha256(value: &str) -> Result<Vec<u8>, RepositoryError> {
    if value.len() != 64 {
        return Err(RepositoryError::InvalidRequest(
            "expected_sha256 must be 64 hex characters",
        ));
    }
    let mut bytes = Vec::with_capacity(32);
    for pair in value.as_bytes().chunks(2) {
        let [high, low] = pair else {
            return Err(RepositoryError::InvalidRequest(
                "expected_sha256 is invalid",
            ));
        };
        let high = hex_nibble(*high).ok_or(RepositoryError::InvalidRequest(
            "expected_sha256 is invalid",
        ))?;
        let low = hex_nibble(*low).ok_or(RepositoryError::InvalidRequest(
            "expected_sha256 is invalid",
        ))?;
        bytes.push((high << 4) | low);
    }
    Ok(bytes)
}

fn hex_nibble(value: u8) -> Option<u8> {
    match value {
        b'0'..=b'9' => Some(value - b'0'),
        b'a'..=b'f' => Some(value - b'a' + 10),
        _ => None,
    }
}
