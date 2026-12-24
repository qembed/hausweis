use std::{
    str::FromStr,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use buffa::Message;
use buffa_types::google::protobuf::Timestamp;
use connectrpc::{ConnectError, RequestContext, Response, ServiceRequest, ServiceResult};
use hausweis_auth_context::VerifiedActorContext;
use hausweis_proto::proto::hausweis::{
    construction_project::v1::{GetConstructionProjectRequest, GetProjectBaselineRequest},
    project_documents::v1::{
        ArchiveDocumentRequest, ArchiveDocumentResponse, CreateDocumentDownloadRequest,
        CreateDocumentDownloadResponse, CreateDocumentRequest, CreateDocumentResponse,
        CreateDocumentUploadRequest, CreateDocumentUploadResponse, DocumentScanState,
        FinalizeDocumentUploadRequest, FinalizeDocumentUploadResponse, GetDocumentRequest,
        GetDocumentResponse, GetDocumentVersionRequest, GetDocumentVersionResponse,
        ListProjectDocumentsRequest, ListProjectDocumentsResponse, ProjectDocument,
        ProjectDocumentState, ProjectDocumentVersion, ProjectDocumentsService,
        RequiredUploadHeader,
    },
};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    NewDocumentMetadata,
    repository::{CreateDocumentCommand, RepositoryError, create_document_with_upload_intent},
    storage::{ObjectKey, StorageAdapter, StorageError, UploadConstraints},
};

#[derive(Clone)]
pub struct ProjectDocumentsServiceImpl {
    pool: PgPool,
    storage: Arc<dyn StorageAdapter>,
    construction_project_url: String,
    http: reqwest::Client,
}

impl ProjectDocumentsServiceImpl {
    pub fn new(
        pool: PgPool,
        storage: Arc<dyn StorageAdapter>,
        construction_project_url: impl Into<String>,
    ) -> Result<Self, reqwest::Error> {
        Ok(Self {
            pool,
            storage,
            construction_project_url: construction_project_url
                .into()
                .trim_end_matches('/')
                .to_owned(),
            http: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(5))
                .build()?,
        })
    }

    fn actor(context: &RequestContext) -> Result<Uuid, ConnectError> {
        let actor = context
            .extensions()
            .get::<VerifiedActorContext>()
            .ok_or_else(|| ConnectError::unauthenticated("verified actor context is required"))?;
        Uuid::from_str(&actor.subject)
            .map_err(|_| ConnectError::unauthenticated("authenticated subject is not a user UUID"))
    }

    fn authorization_header(context: &RequestContext) -> Result<String, ConnectError> {
        context
            .header("authorization")
            .and_then(|value| value.to_str().ok())
            .filter(|value| value.starts_with("Bearer ") && value.len() > 7)
            .map(str::to_owned)
            .ok_or_else(|| ConnectError::unauthenticated("bearer authorization is required"))
    }

    async fn authorize_project(
        &self,
        context: &RequestContext,
        project_id: Uuid,
        baseline_version: u64,
    ) -> Result<(), ConnectError> {
        let authorization = Self::authorization_header(context)?;
        let project_request = GetConstructionProjectRequest {
            project_id: project_id.to_string(),
            ..Default::default()
        };
        self.call_owner_scoped_rpc(
            &authorization,
            "/hausweis.construction_project.v1.ConstructionProjectService/GetConstructionProject",
            &project_request,
        )
        .await?;

        let baseline_request = GetProjectBaselineRequest {
            project_id: project_id.to_string(),
            version: baseline_version,
            ..Default::default()
        };
        self.call_owner_scoped_rpc(
            &authorization,
            "/hausweis.construction_project.v1.ConstructionProjectService/GetProjectBaseline",
            &baseline_request,
        )
        .await
    }

    async fn call_owner_scoped_rpc<M: Message>(
        &self,
        authorization: &str,
        method: &str,
        message: &M,
    ) -> Result<(), ConnectError> {
        let response = self
            .http
            .post(format!("{}{}", self.construction_project_url, method))
            .header(reqwest::header::AUTHORIZATION, authorization)
            .header(reqwest::header::CONTENT_TYPE, "application/proto")
            .header("connect-protocol-version", "1")
            .body(message.encode_to_vec())
            .send()
            .await
            .map_err(|_| {
                hausweis_service_runtime::unavailable_error(
                    "project-documents",
                    "project authorization",
                )
            })?;

        match response.status().as_u16() {
            200 => Ok(()),
            401 => Err(ConnectError::unauthenticated("authentication is required")),
            403 => Err(ConnectError::permission_denied("project access denied")),
            404 => Err(ConnectError::not_found("construction project not found")),
            429 | 500..=599 => Err(hausweis_service_runtime::unavailable_error(
                "project-documents",
                "project authorization",
            )),
            _ => Err(hausweis_service_runtime::internal_error(
                "project-documents",
                "project authorization",
            )),
        }
    }

    async fn handle_create_document(
        &self,
        context: RequestContext,
        request: ServiceRequest<'_, CreateDocumentRequest>,
    ) -> ServiceResult<CreateDocumentResponse> {
        let actor_id = Self::actor(&context)?;
        let project_id = Uuid::parse_str(&request.project_id)
            .map_err(|_| ConnectError::invalid_argument("project_id must be a UUID"))?;
        if request.baseline_version == 0 || request.baseline_version > i64::MAX as u64 {
            return Err(ConnectError::invalid_argument(
                "baseline_version must be positive and within range",
            ));
        }

        let document_type = request.document_type.to_i32();
        let classification = request.classification.to_i32();
        if classification != 1 {
            return Err(ConnectError::invalid_argument(
                "only PROJECT_CONFIDENTIAL classification is supported",
            ));
        }

        self.authorize_project(&context, project_id, request.baseline_version)
            .await?;

        let metadata = NewDocumentMetadata {
            project_id,
            baseline_version: request.baseline_version,
            document_type,
            display_name: request.display_name.trim().to_owned(),
            original_filename: request.original_filename.to_string(),
            declared_media_type: request.declared_media_type.to_string(),
            expected_size_bytes: request.expected_size_bytes,
            expected_sha256: if request.expected_sha256.is_empty() {
                None
            } else {
                Some(request.expected_sha256.to_string())
            },
        };
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| {
                hausweis_service_runtime::internal_error(
                    "project-documents",
                    "read system clock",
                )
            })?
            .as_secs() as i64;

        let created = create_document_with_upload_intent(
            &self.pool,
            CreateDocumentCommand {
                actor_id,
                metadata,
                idempotency_key: request.idempotency_key.to_string(),
                now_unix: now,
            },
        )
        .await
        .map_err(map_repository_error)?;

        if created.expires_at_unix <= now {
            return Err(ConnectError::failed_precondition(
                "upload intent has expired; create a new upload intent",
            ));
        }

        let key = ObjectKey::quarantine(created.object_id);
        let presigned = self
            .storage
            .presign_upload(
                &key,
                &UploadConstraints {
                    content_type: created.declared_media_type.clone(),
                    max_size_bytes: created.expected_size_bytes,
                    expires_at_unix: created.expires_at_unix,
                },
            )
            .await
            .map_err(map_storage_error)?;

        let timestamp = Timestamp::from_unix_secs(now);
        let document = ProjectDocument {
            document_id: created.document_id.to_string(),
            project_id: created.project_id.to_string(),
            document_type: request.document_type.into(),
            display_name: request.display_name.trim().to_owned(),
            classification: request.classification.into(),
            state: ProjectDocumentState::PROJECT_DOCUMENT_STATE_ACTIVE.into(),
            current_version: created.version,
            created_at: Some(timestamp.clone()).into(),
            updated_at: Some(timestamp).into(),
            ..Default::default()
        };
        let version = ProjectDocumentVersion {
            document_id: created.document_id.to_string(),
            version: created.version,
            baseline_version: created.baseline_version,
            original_sha256: String::new(),
            size_bytes: created.expected_size_bytes,
            detected_media_type: String::new(),
            original_filename: request.original_filename.to_string(),
            scan_state: DocumentScanState::DOCUMENT_SCAN_STATE_PENDING.into(),
            uploaded_by_user_id: actor_id.to_string(),
            ..Default::default()
        };

        Ok(Response::ok(CreateDocumentResponse {
            document: Some(document).into(),
            version: Some(version).into(),
            upload_intent_id: created.upload_intent_id.to_string(),
            upload_url: presigned.url,
            required_headers: presigned
                .required_headers
                .into_iter()
                .map(|(name, value)| RequiredUploadHeader {
                    name,
                    value,
                    ..Default::default()
                })
                .collect(),
            upload_url_expires_at: Some(Timestamp::from_unix_secs(presigned.expires_at_unix))
                .into(),
            ..Default::default()
        }))
    }
}

fn map_repository_error(error: RepositoryError) -> ConnectError {
    match error {
        RepositoryError::InvalidRequest(message) => ConnectError::invalid_argument(message),
        RepositoryError::IdempotencyConflict => {
            ConnectError::already_exists("idempotency_key was used with a different request")
        }
        RepositoryError::Database(database_error) => hausweis_service_runtime::database_error(
            database_error,
            "project-documents",
            "create document",
        ),
    }
}

fn map_storage_error(error: StorageError) -> ConnectError {
    match error {
        StorageError::InvalidRequest => {
            ConnectError::invalid_argument("upload constraints are invalid")
        }
        StorageError::Unavailable => {
            hausweis_service_runtime::unavailable_error("project-documents", "create upload URL")
        }
        _ => hausweis_service_runtime::internal_error("project-documents", "create upload URL"),
    }
}

#[allow(refining_impl_trait)]
impl ProjectDocumentsService for ProjectDocumentsServiceImpl {
    async fn create_document(
        &self,
        context: RequestContext,
        request: ServiceRequest<'_, CreateDocumentRequest>,
    ) -> ServiceResult<CreateDocumentResponse> {
        self.handle_create_document(context, request).await
    }

    async fn create_document_upload(
        &self,
        _context: RequestContext,
        _request: ServiceRequest<'_, CreateDocumentUploadRequest>,
    ) -> ServiceResult<CreateDocumentUploadResponse> {
        Err(ConnectError::unimplemented(
            "CreateDocumentUpload is not implemented",
        ))
    }

    async fn finalize_document_upload(
        &self,
        _context: RequestContext,
        _request: ServiceRequest<'_, FinalizeDocumentUploadRequest>,
    ) -> ServiceResult<FinalizeDocumentUploadResponse> {
        Err(ConnectError::unimplemented(
            "FinalizeDocumentUpload is not implemented",
        ))
    }

    async fn get_document(
        &self,
        _context: RequestContext,
        _request: ServiceRequest<'_, GetDocumentRequest>,
    ) -> ServiceResult<GetDocumentResponse> {
        Err(ConnectError::unimplemented(
            "GetDocument is not implemented",
        ))
    }

    async fn list_project_documents(
        &self,
        _context: RequestContext,
        _request: ServiceRequest<'_, ListProjectDocumentsRequest>,
    ) -> ServiceResult<ListProjectDocumentsResponse> {
        Err(ConnectError::unimplemented(
            "ListProjectDocuments is not implemented",
        ))
    }

    async fn get_document_version(
        &self,
        _context: RequestContext,
        _request: ServiceRequest<'_, GetDocumentVersionRequest>,
    ) -> ServiceResult<GetDocumentVersionResponse> {
        Err(ConnectError::unimplemented(
            "GetDocumentVersion is not implemented",
        ))
    }

    async fn create_document_download(
        &self,
        _context: RequestContext,
        _request: ServiceRequest<'_, CreateDocumentDownloadRequest>,
    ) -> ServiceResult<CreateDocumentDownloadResponse> {
        Err(ConnectError::unimplemented(
            "CreateDocumentDownload is not implemented",
        ))
    }

    async fn archive_document(
        &self,
        _context: RequestContext,
        _request: ServiceRequest<'_, ArchiveDocumentRequest>,
    ) -> ServiceResult<ArchiveDocumentResponse> {
        Err(ConnectError::unimplemented(
            "ArchiveDocument is not implemented",
        ))
    }
}
