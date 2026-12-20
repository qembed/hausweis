use std::str::FromStr;

use buffa::{Message, MessageView};
use buffa_types::google::protobuf::Timestamp;
use connectrpc::{ConnectError, RequestContext, Response, ServiceRequest, ServiceResult};
use hausweis_auth_context::VerifiedActorContext;
use hausweis_proto::proto::hausweis::{
    construction_project::v1::{
        ConstructionProject, ConstructionProjectCreatedPayload, ConstructionProjectService,
        ConstructionProjectStatus, CreateConstructionProjectRequest,
        CreateConstructionProjectResponse, GetConstructionProjectRequest,
        GetConstructionProjectResponse, GetProjectBaselineRequest, GetProjectBaselineResponse,
        HouseProfile, ListMyConstructionProjectsRequest, ListMyConstructionProjectsResponse,
        ProjectBaseline, ProjectBaselinePublishedPayload, ProjectSite,
        PublishProjectBaselineRequest, PublishProjectBaselineResponse,
    },
    events::v1::EventEnvelope,
};
use ring::digest::{digest, SHA256};
use sqlx::{PgPool, Postgres, Row, Transaction};
use uuid::Uuid;

pub async fn migrate(pool: &PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!("./migrations").run(pool).await
}

#[derive(Clone)]
pub struct ConstructionProjectServiceImpl {
    pool: PgPool,
}

impl ConstructionProjectServiceImpl {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    fn actor(context: &RequestContext) -> Result<Uuid, ConnectError> {
        let actor = context.extensions().get::<VerifiedActorContext>()
            .ok_or_else(|| ConnectError::unauthenticated("verified actor context is required"))?;
        Uuid::from_str(&actor.subject)
            .map_err(|_| ConnectError::unauthenticated("authenticated subject is not a user UUID"))
    }

    async fn create(
        &self,
        owner: Uuid,
        request: CreateConstructionProjectRequest,
    ) -> ServiceResult<CreateConstructionProjectResponse> {
        let display_name = validate_display_name(&request.display_name)?;
        let profile = validate_house_profile(request.house_profile.to_i32())?;
        let site = validate_site(request.site.as_option().cloned().ok_or_else(|| {
            ConnectError::invalid_argument("site is required")
        })?)?;
        let key = request.idempotency_key.trim();
        if key.is_empty() || key.len() > 128 {
            return Err(ConnectError::invalid_argument("idempotency_key must be between 1 and 128 bytes"));
        }
        // Length-prefix each value to avoid delimiter ambiguity in owner-supplied text.
        let mut fingerprint_input = Vec::new();
        for field in [
            display_name.as_bytes(),
            site.country_code.as_bytes(),
            site.cadastral_designation.as_bytes(),
            site.address.as_bytes(),
            site.municipality.as_bytes(),
        ] {
            fingerprint_input.extend_from_slice(&(field.len() as u64).to_be_bytes());
            fingerprint_input.extend_from_slice(field);
        }
        fingerprint_input.extend_from_slice(&profile.to_be_bytes());
        fingerprint_input.push(u8::from(site.coordinates_present));
        fingerprint_input.extend_from_slice(&site.latitude.to_bits().to_be_bytes());
        fingerprint_input.extend_from_slice(&site.longitude.to_bits().to_be_bytes());
        let fingerprint = digest(&SHA256, &fingerprint_input);
        let fingerprint_bytes: &[u8] = fingerprint.as_ref();
        let project_id = Uuid::new_v4();
        let mut tx = self.pool.begin().await.map_err(db_error)?;

        // Serialize concurrent retries for the same owner/key before checking the idempotency row.
        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
            .bind(format!("{owner}:{key}"))
            .execute(&mut *tx).await.map_err(db_error)?;

        let existing = sqlx::query(
            "SELECT request_hash, project_id FROM project_idempotency_keys WHERE owner_user_id=$1 AND idempotency_key=$2"
        ).bind(owner).bind(key).fetch_optional(&mut *tx).await.map_err(db_error)?;
        if let Some(row) = existing {
            let old_hash: Vec<u8> = row.try_get("request_hash").map_err(db_error)?;
            if old_hash.as_slice() != fingerprint_bytes {
                return Err(ConnectError::already_exists("idempotency_key was already used with a different request"));
            }
            let existing_id: Uuid = row.try_get("project_id").map_err(db_error)?;
            let project_row = sqlx::query("SELECT * FROM construction_projects WHERE id=$1 AND owner_user_id=$2")
                .bind(existing_id).bind(owner).fetch_one(&mut *tx).await.map_err(db_error)?;
            let baseline_row = sqlx::query("SELECT * FROM project_baselines WHERE project_id=$1 AND version=1")
                .bind(existing_id).fetch_one(&mut *tx).await.map_err(db_error)?;
            let project = project_from_row(&project_row)?;
            let baseline = baseline_from_row(&baseline_row)?;
            tx.commit().await.map_err(db_error)?;
            return Response::ok(CreateConstructionProjectResponse {
                project: Some(project).into(),
                baseline: Some(baseline).into(),
                ..Default::default()
            });
        }

        let row = sqlx::query(
            "INSERT INTO construction_projects (id, owner_user_id) VALUES ($1,$2) RETURNING *"
        ).bind(project_id).bind(owner).fetch_one(&mut *tx).await.map_err(db_error)?;
        let project = project_from_row(&row)?;
        let baseline_row = insert_baseline(
            &mut tx,
            BaselineDraft {
                project_id,
                version: 1,
                display_name: &display_name,
                profile,
                site: &site,
                reason: "",
                actor: owner,
            },
        )
        .await?;
        let baseline = baseline_from_row(&baseline_row)?;

        sqlx::query("INSERT INTO project_idempotency_keys(owner_user_id,idempotency_key,request_hash,project_id) VALUES ($1,$2,$3,$4)")
            .bind(owner).bind(key).bind(fingerprint_bytes).bind(project_id)
            .execute(&mut *tx).await.map_err(db_error)?;
        write_audit(&mut tx, project_id, owner, "construction_project.created", 1).await?;
        enqueue_event(
            &mut tx, project_id, owner, 1, "construction_project.created",
            ConstructionProjectCreatedPayload {
                project_id: project_id.to_string(),
                owner_user_id: owner.to_string(),
                baseline_version: 1,
                occurred_at: Some(timestamp(chrono::Utc::now())).into(),
                ..Default::default()
            }.encode_to_vec(),
        ).await?;
        tx.commit().await.map_err(db_error)?;

        Response::ok(CreateConstructionProjectResponse {
            project: Some(project).into(),
            baseline: Some(baseline).into(),
            ..Default::default()
        })
    }

    async fn get(&self, owner: Uuid, project_id: &str) -> ServiceResult<GetConstructionProjectResponse> {
        let id = parse_id(project_id)?;
        let row = sqlx::query(
            "SELECT * FROM construction_projects WHERE id=$1 AND owner_user_id=$2"
        ).bind(id).bind(owner).fetch_optional(&self.pool).await.map_err(db_error)?;
        let Some(row) = row else { return Err(not_found()); };
        let project = project_from_row(&row)?;
        let version: i64 = row.try_get("current_baseline_version").map_err(db_error)?;
        let baseline_row = sqlx::query("SELECT * FROM project_baselines WHERE project_id=$1 AND version=$2")
            .bind(id).bind(version).fetch_one(&self.pool).await.map_err(db_error)?;
        Response::ok(GetConstructionProjectResponse {
            project: Some(project).into(),
            current_baseline: Some(baseline_from_row(&baseline_row)?).into(),
            ..Default::default()
        })
    }

    async fn list(&self, owner: Uuid, request: ListMyConstructionProjectsRequest) -> ServiceResult<ListMyConstructionProjectsResponse> {
        let page_size = if request.page_size == 0 { 20_i64 } else { request.page_size.min(100) as i64 };
        let offset = if request.page_token.is_empty() { 0_i64 } else {
            request.page_token.parse::<i64>().ok().filter(|v| *v >= 0 && *v <= 1_000_000)
                .ok_or_else(|| ConnectError::invalid_argument("invalid page_token"))?
        };
        let rows = sqlx::query(
            "SELECT * FROM construction_projects WHERE owner_user_id=$1 ORDER BY created_at DESC,id DESC LIMIT $2 OFFSET $3"
        ).bind(owner).bind(page_size + 1).bind(offset).fetch_all(&self.pool).await.map_err(db_error)?;
        let has_more = rows.len() as i64 > page_size;
        let mut projects = Vec::with_capacity(rows.len().min(page_size as usize));
        for row in rows.into_iter().take(page_size as usize) {
            projects.push(project_from_row(&row)?);
        }
        let next_page_token = if has_more { (offset + page_size).to_string() } else { String::new() };
        Response::ok(ListMyConstructionProjectsResponse { projects, next_page_token, ..Default::default() })
    }

    async fn publish_baseline(&self, owner: Uuid, request: PublishProjectBaselineRequest) -> ServiceResult<PublishProjectBaselineResponse> {
        let id = parse_id(&request.project_id)?;
        if request.expected_current_version == 0 {
            return Err(ConnectError::invalid_argument("expected_current_version is required"));
        }
        let reason = request.change_reason.trim();
        if reason.is_empty() || reason.len() > 1000 {
            return Err(ConnectError::invalid_argument("change_reason must be between 1 and 1000 bytes"));
        }
        let display_name = validate_display_name(&request.display_name)?;
        let profile = validate_house_profile(request.house_profile.to_i32())?;
        let site = validate_site(request.site.as_option().cloned().ok_or_else(|| ConnectError::invalid_argument("site is required"))?)?;
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        let current = sqlx::query("SELECT * FROM construction_projects WHERE id=$1 AND owner_user_id=$2 FOR UPDATE")
            .bind(id).bind(owner).fetch_optional(&mut *tx).await.map_err(db_error)?;
        let Some(current) = current else { return Err(not_found()); };
        let current_version: i64 = current.try_get("current_baseline_version").map_err(db_error)?;
        if current_version as u64 != request.expected_current_version {
            return Err(ConnectError::aborted("project baseline version conflict; reload before retrying"));
        }
        let next_version = current_version + 1;
        let row = insert_baseline(
            &mut tx,
            BaselineDraft {
                project_id: id,
                version: next_version,
                display_name: &display_name,
                profile,
                site: &site,
                reason,
                actor: owner,
            },
        )
        .await?;
        sqlx::query("UPDATE construction_projects SET current_baseline_version=$2, updated_at=now() WHERE id=$1")
            .bind(id).bind(next_version).execute(&mut *tx).await.map_err(db_error)?;
        let baseline = baseline_from_row(&row)?;
        write_audit(&mut tx, id, owner, "project_baseline.published", next_version).await?;
        enqueue_event(
            &mut tx, id, owner, next_version, "project_baseline.published",
            ProjectBaselinePublishedPayload {
                project_id: id.to_string(),
                owner_user_id: owner.to_string(),
                baseline_version: next_version as u64,
                change_reason: reason.to_owned(),
                occurred_at: Some(timestamp(chrono::Utc::now())).into(),
                ..Default::default()
            }.encode_to_vec(),
        ).await?;
        tx.commit().await.map_err(db_error)?;
        Response::ok(PublishProjectBaselineResponse { baseline: Some(baseline).into(), ..Default::default() })
    }

    async fn get_baseline(&self, owner: Uuid, project_id: &str, version: u64) -> ServiceResult<GetProjectBaselineResponse> {
        let id = parse_id(project_id)?;
        if version == 0 || version > i64::MAX as u64 {
            return Err(ConnectError::invalid_argument("version must be positive"));
        }
        let exists = sqlx::query("SELECT 1 FROM construction_projects WHERE id=$1 AND owner_user_id=$2")
            .bind(id).bind(owner).fetch_optional(&self.pool).await.map_err(db_error)?;
        if exists.is_none() { return Err(not_found()); }
        let row = sqlx::query("SELECT * FROM project_baselines WHERE project_id=$1 AND version=$2")
            .bind(id).bind(version as i64).fetch_optional(&self.pool).await.map_err(db_error)?;
        let Some(row) = row else { return Err(not_found()); };
        Response::ok(GetProjectBaselineResponse { baseline: Some(baseline_from_row(&row)?).into(), ..Default::default() })
    }
}

#[allow(refining_impl_trait)]
impl ConstructionProjectService for ConstructionProjectServiceImpl {
    async fn create_construction_project(&self, context: RequestContext, request: ServiceRequest<'_, CreateConstructionProjectRequest>) -> ServiceResult<CreateConstructionProjectResponse> {
        let site = request
            .site
            .as_option()
            .map(|site| site.to_owned_message())
            .transpose()
            .map_err(|_| hausweis_service_runtime::internal_error("construction-project", "decode site message"))?;
        let request = CreateConstructionProjectRequest {
            idempotency_key: request.idempotency_key.to_string(),
            display_name: request.display_name.to_string(),
            house_profile: request.house_profile,
            site: site.into(),
            ..Default::default()
        };
        self.create(Self::actor(&context)?, request).await
    }
    async fn get_construction_project(&self, context: RequestContext, request: ServiceRequest<'_, GetConstructionProjectRequest>) -> ServiceResult<GetConstructionProjectResponse> {
        self.get(Self::actor(&context)?, request.project_id).await
    }
    async fn list_my_construction_projects(&self, context: RequestContext, request: ServiceRequest<'_, ListMyConstructionProjectsRequest>) -> ServiceResult<ListMyConstructionProjectsResponse> {
        let request = ListMyConstructionProjectsRequest {
            page_size: request.page_size,
            page_token: request.page_token.to_string(),
            ..Default::default()
        };
        self.list(Self::actor(&context)?, request).await
    }
    async fn publish_project_baseline(&self, context: RequestContext, request: ServiceRequest<'_, PublishProjectBaselineRequest>) -> ServiceResult<PublishProjectBaselineResponse> {
        let site = request
            .site
            .as_option()
            .map(|site| site.to_owned_message())
            .transpose()
            .map_err(|_| hausweis_service_runtime::internal_error("construction-project", "decode site message"))?;
        let request = PublishProjectBaselineRequest {
            project_id: request.project_id.to_string(),
            expected_current_version: request.expected_current_version,
            change_reason: request.change_reason.to_string(),
            display_name: request.display_name.to_string(),
            house_profile: request.house_profile,
            site: site.into(),
            ..Default::default()
        };
        self.publish_baseline(Self::actor(&context)?, request).await
    }
    async fn get_project_baseline(&self, context: RequestContext, request: ServiceRequest<'_, GetProjectBaselineRequest>) -> ServiceResult<GetProjectBaselineResponse> {
        self.get_baseline(Self::actor(&context)?, request.project_id, request.version).await
    }
}

fn validate_display_name(value: &str) -> Result<String, ConnectError> {
    let value = value.trim();
    if value.is_empty() || value.len() > 160 { return Err(ConnectError::invalid_argument("display_name must be between 1 and 160 bytes")); }
    Ok(value.to_owned())
}
fn validate_house_profile(value: i32) -> Result<i16, ConnectError> {
    if value == 1 { Ok(1) } else { Err(ConnectError::invalid_argument("house_profile must be DETACHED_SINGLE_FAMILY")) }
}
fn validate_site(site: ProjectSite) -> Result<ProjectSite, ConnectError> {
    if !site.country_code.trim().eq_ignore_ascii_case("LV") {
        return Err(ConnectError::invalid_argument("country_code must be LV for the current MVP"));
    }
    if site.cadastral_designation.len() > 128 || site.address.len() > 512 || site.municipality.len() > 160 {
        return Err(ConnectError::invalid_argument("site fields exceed their maximum length"));
    }
    if site.coordinates_present && (!site.latitude.is_finite() || !site.longitude.is_finite() || !(-90.0..=90.0).contains(&site.latitude) || !(-180.0..=180.0).contains(&site.longitude)) {
        return Err(ConnectError::invalid_argument("site coordinates are invalid"));
    }
    if !site.coordinates_present && (site.latitude != 0.0 || site.longitude != 0.0) {
        return Err(ConnectError::invalid_argument("coordinates_present must be true when coordinates are supplied"));
    }
    if site.cadastral_designation.trim().is_empty() && site.address.trim().is_empty() && !site.coordinates_present {
        return Err(ConnectError::invalid_argument("site requires a cadastral designation, address, or coordinates"));
    }
    Ok(ProjectSite {
        country_code: "LV".into(),
        cadastral_designation: site.cadastral_designation.trim().to_owned(),
        address: site.address.trim().to_owned(),
        municipality: site.municipality.trim().to_owned(),
        ..site
    })
}
fn parse_id(value: &str) -> Result<Uuid, ConnectError> {
    Uuid::parse_str(value).map_err(|_| ConnectError::invalid_argument("project_id must be a UUID"))
}
fn not_found() -> ConnectError { ConnectError::not_found("construction project not found") }
fn db_error<E>(_error: E) -> ConnectError { hausweis_service_runtime::internal_error("construction-project", "database operation") }
fn timestamp(value: chrono::DateTime<chrono::Utc>) -> Timestamp { Timestamp::from_unix_secs(value.timestamp()) }

fn project_from_row(row: &sqlx::postgres::PgRow) -> Result<ConstructionProject, ConnectError> {
    let status: i16 = row.try_get("status").map_err(db_error)?;
    let created_at: chrono::DateTime<chrono::Utc> = row.try_get("created_at").map_err(db_error)?;
    let updated_at: chrono::DateTime<chrono::Utc> = row.try_get("updated_at").map_err(db_error)?;
    Ok(ConstructionProject {
        project_id: row.try_get::<Uuid, _>("id").map_err(db_error)?.to_string(),
        owner_user_id: row.try_get::<Uuid, _>("owner_user_id").map_err(db_error)?.to_string(),
        status: if status == 2 { ConstructionProjectStatus::CONSTRUCTION_PROJECT_STATUS_ARCHIVED } else { ConstructionProjectStatus::CONSTRUCTION_PROJECT_STATUS_ACTIVE }.into(),
        current_baseline_version: row.try_get::<i64, _>("current_baseline_version").map_err(db_error)? as u64,
        created_at: Some(timestamp(created_at)).into(),
        updated_at: Some(timestamp(updated_at)).into(),
        ..Default::default()
    })
}

fn baseline_from_row(row: &sqlx::postgres::PgRow) -> Result<ProjectBaseline, ConnectError> {
    let latitude: Option<f64> = row.try_get("latitude").map_err(db_error)?;
    let longitude: Option<f64> = row.try_get("longitude").map_err(db_error)?;
    let published_at: chrono::DateTime<chrono::Utc> = row.try_get("published_at").map_err(db_error)?;
    let profile: i16 = row.try_get("house_profile").map_err(db_error)?;
    let site = ProjectSite {
        country_code: row.try_get::<String, _>("country_code").map_err(db_error)?.trim().to_owned(),
        cadastral_designation: row.try_get("cadastral_designation").map_err(db_error)?,
        address: row.try_get("address").map_err(db_error)?,
        municipality: row.try_get("municipality").map_err(db_error)?,
        latitude: latitude.unwrap_or_default(),
        longitude: longitude.unwrap_or_default(),
        coordinates_present: latitude.is_some() && longitude.is_some(),
        ..Default::default()
    };
    Ok(ProjectBaseline {
        project_id: row.try_get::<Uuid, _>("project_id").map_err(db_error)?.to_string(),
        version: row.try_get::<i64, _>("version").map_err(db_error)? as u64,
        display_name: row.try_get("display_name").map_err(db_error)?,
        house_profile: if profile == 1 { HouseProfile::HOUSE_PROFILE_DETACHED_SINGLE_FAMILY } else { HouseProfile::HOUSE_PROFILE_UNSPECIFIED }.into(),
        site: Some(site).into(),
        change_reason: row.try_get("change_reason").map_err(db_error)?,
        published_at: Some(timestamp(published_at)).into(),
        published_by_user_id: row.try_get::<Uuid, _>("published_by_user_id").map_err(db_error)?.to_string(),
        ..Default::default()
    })
}

struct BaselineDraft<'a> {
    project_id: Uuid,
    version: i64,
    display_name: &'a str,
    profile: i16,
    site: &'a ProjectSite,
    reason: &'a str,
    actor: Uuid,
}

async fn insert_baseline(
    tx: &mut Transaction<'_, Postgres>,
    draft: BaselineDraft<'_>,
) -> Result<sqlx::postgres::PgRow, ConnectError> {
    sqlx::query(
        "INSERT INTO project_baselines(project_id,version,display_name,house_profile,country_code,cadastral_designation,address,municipality,latitude,longitude,change_reason,published_by_user_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12) RETURNING *"
    )
    .bind(draft.project_id)
    .bind(draft.version)
    .bind(draft.display_name)
    .bind(draft.profile)
    .bind(&draft.site.country_code)
    .bind(&draft.site.cadastral_designation)
    .bind(&draft.site.address)
    .bind(&draft.site.municipality)
    .bind(if draft.site.coordinates_present { Some(draft.site.latitude) } else { None })
    .bind(if draft.site.coordinates_present { Some(draft.site.longitude) } else { None })
    .bind(draft.reason)
    .bind(draft.actor)
    .fetch_one(&mut **tx)
    .await
    .map_err(db_error)
}

async fn write_audit(tx: &mut Transaction<'_, Postgres>, project_id: Uuid, actor: Uuid, action: &str, version: i64) -> Result<(), ConnectError> {
    sqlx::query("INSERT INTO project_audit_events(id,project_id,actor_user_id,action,aggregate_version) VALUES($1,$2,$3,$4,$5)")
        .bind(Uuid::new_v4()).bind(project_id).bind(actor).bind(action).bind(version)
        .execute(&mut **tx).await.map_err(db_error)?;
    Ok(())
}

async fn enqueue_event(
    tx: &mut Transaction<'_, Postgres>, project_id: Uuid, owner: Uuid,
    version: i64, event_type: &str, payload: Vec<u8>,
) -> Result<(), ConnectError> {
    let event_id = Uuid::new_v4();
    let now = chrono::Utc::now();
    let envelope = EventEnvelope {
        event_id: event_id.to_string(),
        event_type: event_type.to_owned(),
        event_version: 1,
        occurred_at: Some(timestamp(now)).into(),
        producer: "construction-project-service".into(),
        tenant_id: String::new(),
        subject_type: "construction_project".into(),
        subject_id: project_id.to_string(),
        correlation_id: event_id.to_string(),
        causation_id: event_id.to_string(),
        payload,
        ..Default::default()
    };
    sqlx::query("INSERT INTO outbox_events(id,aggregate_id,aggregate_version,event_type,event_version,payload) VALUES($1,$2,$3,$4,1,$5)")
        .bind(event_id).bind(project_id).bind(version).bind(event_type).bind(envelope.encode_to_vec())
        .execute(&mut **tx).await.map_err(db_error)?;
    let _ = owner;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn site_requires_a_location_reference() {
        let site = ProjectSite { country_code: "LV".into(), ..Default::default() };
        assert!(validate_site(site).is_err());
    }
    #[test]
    fn coordinates_must_be_a_valid_pair() {
        let site = ProjectSite { country_code: "LV".into(), latitude: 56.9, longitude: 24.1, coordinates_present: true, ..Default::default() };
        assert!(validate_site(site).is_ok());
        let invalid = ProjectSite { country_code: "LV".into(), latitude: 91.0, longitude: 24.1, coordinates_present: true, ..Default::default() };
        assert!(validate_site(invalid).is_err());
    }
    #[test]
    fn only_the_pilot_house_profile_is_accepted() {
        assert_eq!(validate_house_profile(1).unwrap(), 1);
        assert!(validate_house_profile(0).is_err());
        assert!(validate_house_profile(2).is_err());
    }
}
