use std::{
    str::FromStr,
    time::{SystemTime, UNIX_EPOCH},
};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use buffa::Message;
use buffa_types::google::protobuf::Timestamp;
use connectrpc::{ConnectError, RequestContext, Response, ServiceRequest, ServiceResult};
use hausweis_auth_context::VerifiedActorContext;
use hausweis_proto::proto::hausweis::passport::v1::{
    ArchivePassportRequest, ArchivePassportResponse, CreatePassportRequest, CreatePassportResponse,
    GetPassportRequest, GetPassportResponse, HousePassport, HousePassportOutboxPayload,
    HousePassportService, ListMyPassportsRequest, ListMyPassportsResponse, PassportLifecycleStage,
    PassportStatus, UpdatePassportRequest, UpdatePassportResponse,
};
use sqlx::{PgPool, Postgres, Row, Transaction};
use uuid::Uuid;

pub async fn migrate(pool: &PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!("./migrations").run(pool).await
}

#[derive(Clone)]
pub struct HousePassportServiceImpl {
    pool: PgPool,
}

impl HousePassportServiceImpl {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    fn actor(ctx: &RequestContext) -> Result<Uuid, ConnectError> {
        let actor = ctx
            .extensions()
            .get::<VerifiedActorContext>()
            .ok_or_else(|| ConnectError::unauthenticated("verified actor context is required"))?;
        Uuid::from_str(&actor.subject).map_err(|_| {
            ConnectError::unauthenticated("authenticated subject is not a valid user id")
        })
    }

    async fn create(
        &self,
        owner: Uuid,
        request: CreatePassportRequest,
    ) -> ServiceResult<CreatePassportResponse> {
        let display_name = request.display_name.trim();
        let country_code = normalize_country_code(&request.country_code)?;
        let location = request.location_description.trim();
        if display_name.is_empty() || display_name.len() > 120 {
            return Err(ConnectError::invalid_argument(
                "display_name must be between 1 and 120 bytes",
            ));
        }
        if location.len() > 2000 {
            return Err(ConnectError::invalid_argument(
                "location_description must not exceed 2000 bytes",
            ));
        }
        let id = Uuid::new_v4();
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        let row = sqlx::query(
            "INSERT INTO house_passports (id, owner_user_id, display_name, country_code, location_description) VALUES ($1,$2,$3,$4,$5) RETURNING *"
        )
        .bind(id).bind(owner).bind(display_name).bind(&country_code).bind(location)
        .fetch_one(&mut *tx).await.map_err(db_error)?;
        let passport = to_proto(&row)?;
        enqueue_event(&mut tx, &passport, "house_passport.created").await?;
        tx.commit().await.map_err(db_error)?;
        Response::ok(CreatePassportResponse {
            passport: Some(passport).into(),
            ..Default::default()
        })
    }

    async fn get(&self, owner: Uuid, passport_id: &str) -> ServiceResult<GetPassportResponse> {
        let id = parse_id(passport_id)?;
        let row = sqlx::query("SELECT * FROM house_passports WHERE id=$1 AND owner_user_id=$2")
            .bind(id)
            .bind(owner)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_error)?;
        let Some(row) = row else {
            return Err(not_found());
        };
        Response::ok(GetPassportResponse {
            passport: Some(to_proto(&row)?).into(),
            ..Default::default()
        })
    }

    async fn list(
        &self,
        owner: Uuid,
        request: ListMyPassportsRequest,
    ) -> ServiceResult<ListMyPassportsResponse> {
        let page_size = if request.page_size == 0 {
            20
        } else {
            request.page_size.min(100) as i64
        };
        let cursor = decode_cursor(&request.page_token)?;
        let rows = if let Some((created_at, id)) = cursor {
            sqlx::query(
                "SELECT * FROM house_passports WHERE owner_user_id=$1 AND (created_at,id)<($2,$3) ORDER BY created_at DESC,id DESC LIMIT $4"
            ).bind(owner).bind(created_at).bind(id).bind(page_size + 1)
                .fetch_all(&self.pool).await.map_err(db_error)?
        } else {
            sqlx::query(
                "SELECT * FROM house_passports WHERE owner_user_id=$1 ORDER BY created_at DESC,id DESC LIMIT $2"
            ).bind(owner).bind(page_size + 1)
                .fetch_all(&self.pool).await.map_err(db_error)?
        };
        let has_more = rows.len() as i64 > page_size;
        let visible = rows
            .into_iter()
            .take(page_size as usize)
            .collect::<Vec<_>>();
        let mut passports = Vec::with_capacity(visible.len());
        for row in &visible {
            passports.push(to_proto(row)?);
        }
        let next_page_token = if has_more {
            let last = visible.last().expect("non-empty page when has_more");
            let created_at: chrono::DateTime<chrono::Utc> =
                last.try_get("created_at").map_err(db_error)?;
            let id: Uuid = last.try_get("id").map_err(db_error)?;
            encode_cursor(created_at, id)
        } else {
            String::new()
        };
        Response::ok(ListMyPassportsResponse {
            passports,
            next_page_token,
            ..Default::default()
        })
    }

    async fn update(
        &self,
        owner: Uuid,
        request: UpdatePassportRequest,
    ) -> ServiceResult<UpdatePassportResponse> {
        let id = parse_id(&request.passport_id)?;
        if request.expected_version == 0 {
            return Err(ConnectError::invalid_argument(
                "expected_version is required",
            ));
        }
        let paths = request
            .update_mask
            .as_option()
            .map(|mask| mask.paths.clone())
            .unwrap_or_default();
        if paths.is_empty()
            || paths.iter().any(|p| {
                !matches!(
                    p.as_str(),
                    "display_name" | "country_code" | "location_description"
                )
            })
        {
            return Err(ConnectError::invalid_argument(
                "update_mask must contain only display_name, country_code, or location_description",
            ));
        }
        let mut display_name: Option<String> = None;
        let mut country_code: Option<String> = None;
        let mut location: Option<String> = None;
        for path in paths {
            match path.as_str() {
                "display_name" => {
                    let value = request.display_name.trim();
                    if value.is_empty() || value.len() > 120 {
                        return Err(ConnectError::invalid_argument(
                            "display_name must be between 1 and 120 bytes",
                        ));
                    }
                    display_name = Some(value.to_owned());
                }
                "country_code" => {
                    country_code = Some(normalize_country_code(&request.country_code)?)
                }
                "location_description" => {
                    let value = request.location_description.trim();
                    if value.len() > 2000 {
                        return Err(ConnectError::invalid_argument(
                            "location_description must not exceed 2000 bytes",
                        ));
                    }
                    location = Some(value.to_owned());
                }
                _ => unreachable!(),
            }
        }
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        let current = sqlx::query(
            "SELECT * FROM house_passports WHERE id=$1 AND owner_user_id=$2 FOR UPDATE",
        )
        .bind(id)
        .bind(owner)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_error)?;
        let Some(current) = current else {
            return Err(not_found());
        };
        let current_version: i64 = current.try_get("version").map_err(db_error)?;
        if current_version as u64 != request.expected_version {
            return Err(ConnectError::aborted(
                "passport version conflict; reload before retrying",
            ));
        }
        let status: i16 = current.try_get("status").map_err(db_error)?;
        if status != 1 {
            return Err(ConnectError::failed_precondition(
                "archived passports cannot be updated",
            ));
        }
        let row = sqlx::query(
            "UPDATE house_passports SET display_name=COALESCE($3,display_name), country_code=COALESCE($4,country_code), location_description=COALESCE($5,location_description), version=version+1, updated_at=now() WHERE id=$1 AND owner_user_id=$2 RETURNING *"
        )
        .bind(id).bind(owner).bind(display_name).bind(country_code).bind(location)
        .fetch_one(&mut *tx).await.map_err(db_error)?;
        let passport = to_proto(&row)?;
        enqueue_event(&mut tx, &passport, "house_passport.updated").await?;
        tx.commit().await.map_err(db_error)?;
        Response::ok(UpdatePassportResponse {
            passport: Some(passport).into(),
            ..Default::default()
        })
    }

    async fn archive(
        &self,
        owner: Uuid,
        request: ArchivePassportRequest,
    ) -> ServiceResult<ArchivePassportResponse> {
        let id = parse_id(&request.passport_id)?;
        if request.expected_version == 0 {
            return Err(ConnectError::invalid_argument(
                "expected_version is required",
            ));
        }
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        let current = sqlx::query(
            "SELECT * FROM house_passports WHERE id=$1 AND owner_user_id=$2 FOR UPDATE",
        )
        .bind(id)
        .bind(owner)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_error)?;
        let Some(current) = current else {
            return Err(not_found());
        };
        let version: i64 = current.try_get("version").map_err(db_error)?;
        if version as u64 != request.expected_version {
            return Err(ConnectError::aborted(
                "passport version conflict; reload before retrying",
            ));
        }
        let status: i16 = current.try_get("status").map_err(db_error)?;
        if status == 2 {
            return Err(ConnectError::failed_precondition(
                "passport is already archived",
            ));
        }
        let row = sqlx::query("UPDATE house_passports SET status=2, archived_at=now(), updated_at=now(), version=version+1 WHERE id=$1 AND owner_user_id=$2 RETURNING *")
            .bind(id).bind(owner).fetch_one(&mut *tx).await.map_err(db_error)?;
        let passport = to_proto(&row)?;
        enqueue_event(&mut tx, &passport, "house_passport.archived").await?;
        let new_version = passport.version;
        tx.commit().await.map_err(db_error)?;
        Response::ok(ArchivePassportResponse {
            archived: true,
            version: new_version,
            ..Default::default()
        })
    }
}

#[allow(refining_impl_trait)]
impl HousePassportService for HousePassportServiceImpl {
    async fn create_passport(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, CreatePassportRequest>,
    ) -> ServiceResult<CreatePassportResponse> {
        self.create(
            Self::actor(&ctx)?,
            CreatePassportRequest {
                display_name: request.display_name.to_string(),
                country_code: request.country_code.to_string(),
                location_description: request.location_description.to_string(),
                ..Default::default()
            },
        )
        .await
    }
    async fn get_passport(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, GetPassportRequest>,
    ) -> ServiceResult<GetPassportResponse> {
        self.get(Self::actor(&ctx)?, request.passport_id).await
    }
    async fn list_my_passports(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, ListMyPassportsRequest>,
    ) -> ServiceResult<ListMyPassportsResponse> {
        self.list(
            Self::actor(&ctx)?,
            ListMyPassportsRequest {
                page_size: request.page_size,
                page_token: request.page_token.to_string(),
                ..Default::default()
            },
        )
        .await
    }
    async fn update_passport(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, UpdatePassportRequest>,
    ) -> ServiceResult<UpdatePassportResponse> {
        self.update(
            Self::actor(&ctx)?,
            UpdatePassportRequest {
                passport_id: request.passport_id.to_string(),
                display_name: request.display_name.to_string(),
                country_code: request.country_code.to_string(),
                location_description: request.location_description.to_string(),
                update_mask: if request.update_mask.is_set() {
                    Some(buffa_types::google::protobuf::FieldMask {
                        paths: request
                            .update_mask
                            .paths
                            .iter()
                            .map(|p| p.to_string())
                            .collect(),
                        ..Default::default()
                    })
                    .into()
                } else {
                    Default::default()
                },
                expected_version: request.expected_version,
                ..Default::default()
            },
        )
        .await
    }
    async fn archive_passport(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, ArchivePassportRequest>,
    ) -> ServiceResult<ArchivePassportResponse> {
        self.archive(
            Self::actor(&ctx)?,
            ArchivePassportRequest {
                passport_id: request.passport_id.to_string(),
                expected_version: request.expected_version,
                ..Default::default()
            },
        )
        .await
    }
}

fn normalize_country_code(value: &str) -> Result<String, ConnectError> {
    let value = value.trim().to_ascii_uppercase();
    if value.is_empty() {
        return Ok(String::new());
    }
    if value.len() != 2 || !value.bytes().all(|b| b.is_ascii_uppercase()) {
        return Err(ConnectError::invalid_argument(
            "country_code must be an ISO 3166-1 alpha-2 code",
        ));
    }
    Ok(value)
}

fn parse_id(value: &str) -> Result<Uuid, ConnectError> {
    Uuid::parse_str(value).map_err(|_| ConnectError::invalid_argument("passport_id must be a UUID"))
}

fn not_found() -> ConnectError {
    ConnectError::not_found("passport not found")
}

fn db_error(error: impl std::fmt::Display) -> ConnectError {
    hausweis_service_runtime::database_error(error, "house-passport", "database operation")
}

fn timestamp(value: chrono::DateTime<chrono::Utc>) -> Timestamp {
    Timestamp::from_unix_secs(value.timestamp())
}

fn to_proto(row: &sqlx::postgres::PgRow) -> Result<HousePassport, ConnectError> {
    let status: i16 = row.try_get("status").map_err(db_error)?;
    let stage: i16 = row.try_get("lifecycle_stage").map_err(db_error)?;
    let archived_at: Option<chrono::DateTime<chrono::Utc>> =
        row.try_get("archived_at").map_err(db_error)?;
    let created_at: chrono::DateTime<chrono::Utc> = row.try_get("created_at").map_err(db_error)?;
    let updated_at: chrono::DateTime<chrono::Utc> = row.try_get("updated_at").map_err(db_error)?;
    let country_code: String = row.try_get("country_code").map_err(db_error)?;
    Ok(HousePassport {
        passport_id: row.try_get::<Uuid, _>("id").map_err(db_error)?.to_string(),
        owner_user_id: row
            .try_get::<Uuid, _>("owner_user_id")
            .map_err(db_error)?
            .to_string(),
        display_name: row.try_get("display_name").map_err(db_error)?,
        country_code: country_code.trim().to_owned(),
        location_description: row.try_get("location_description").map_err(db_error)?,
        status: if status == 2 {
            PassportStatus::PASSPORT_STATUS_ARCHIVED
        } else {
            PassportStatus::PASSPORT_STATUS_ACTIVE
        }
        .into(),
        lifecycle_stage: match stage {
            1 => PassportLifecycleStage::PASSPORT_LIFECYCLE_STAGE_PLANNING,
            2 => PassportLifecycleStage::PASSPORT_LIFECYCLE_STAGE_LAND,
            3 => PassportLifecycleStage::PASSPORT_LIFECYCLE_STAGE_DESIGN,
            4 => PassportLifecycleStage::PASSPORT_LIFECYCLE_STAGE_PERMITTING,
            5 => PassportLifecycleStage::PASSPORT_LIFECYCLE_STAGE_PREPARATION,
            6 => PassportLifecycleStage::PASSPORT_LIFECYCLE_STAGE_CONSTRUCTION,
            7 => PassportLifecycleStage::PASSPORT_LIFECYCLE_STAGE_COMPLETION,
            8 => PassportLifecycleStage::PASSPORT_LIFECYCLE_STAGE_COMPLETED,
            _ => {
                return Err(hausweis_service_runtime::internal_error(
                    "house-passport",
                    "decode lifecycle stage",
                ));
            }
        }
        .into(),
        version: row.try_get::<i64, _>("version").map_err(db_error)? as u64,
        created_at: Some(timestamp(created_at)).into(),
        updated_at: Some(timestamp(updated_at)).into(),
        archived_at: archived_at.map(timestamp).into(),
        ..Default::default()
    })
}

async fn enqueue_event(
    tx: &mut Transaction<'_, Postgres>,
    passport: &HousePassport,
    event_type: &str,
) -> Result<(), ConnectError> {
    let occurred_at = now_unix();
    let payload = HousePassportOutboxPayload {
        passport_id: passport.passport_id.clone(),
        owner_user_id: passport.owner_user_id.clone(),
        display_name: passport.display_name.clone(),
        event_type: event_type.to_owned(),
        aggregate_version: passport.version,
        occurred_at: Some(Timestamp::from_unix_secs(occurred_at as i64)).into(),
        ..Default::default()
    }
    .encode_to_vec();
    sqlx::query("INSERT INTO outbox_events (id,aggregate_id,aggregate_version,event_type,event_version,payload) VALUES ($1,$2,$3,$4,1,$5)")
        .bind(Uuid::new_v4())
        .bind(Uuid::parse_str(&passport.passport_id).map_err(|_| hausweis_service_runtime::internal_error("house-passport", "encode outbox event"))?)
        .bind(passport.version as i64)
        .bind(event_type)
        .bind(payload)
        .execute(&mut **tx).await.map_err(db_error)?;
    Ok(())
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn encode_cursor(created_at: chrono::DateTime<chrono::Utc>, id: Uuid) -> String {
    URL_SAFE_NO_PAD.encode(format!("{}|{}", created_at.to_rfc3339(), id).as_bytes())
}

fn decode_cursor(
    value: &str,
) -> Result<Option<(chrono::DateTime<chrono::Utc>, Uuid)>, ConnectError> {
    if value.is_empty() {
        return Ok(None);
    }
    if value.len() > 512 {
        return Err(ConnectError::invalid_argument("invalid page_token"));
    }
    let decoded = URL_SAFE_NO_PAD
        .decode(value)
        .map_err(|_| ConnectError::invalid_argument("invalid page_token"))?;
    let text = String::from_utf8(decoded)
        .map_err(|_| ConnectError::invalid_argument("invalid page_token"))?;
    let (timestamp, id) = text
        .split_once('|')
        .ok_or_else(|| ConnectError::invalid_argument("invalid page_token"))?;
    let timestamp = chrono::DateTime::parse_from_rfc3339(timestamp)
        .map_err(|_| ConnectError::invalid_argument("invalid page_token"))?
        .with_timezone(&chrono::Utc);
    let id =
        Uuid::parse_str(id).map_err(|_| ConnectError::invalid_argument("invalid page_token"))?;
    Ok(Some((timestamp, id)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn country_code_is_normalized_and_validated() {
        assert_eq!(normalize_country_code("lv").unwrap(), "LV");
        assert_eq!(normalize_country_code("").unwrap(), "");
        assert!(normalize_country_code("LVA").is_err());
        assert!(normalize_country_code("1!").is_err());
    }

    #[test]
    fn pagination_cursor_round_trips() {
        let id = Uuid::new_v4();
        let created_at = chrono::DateTime::parse_from_rfc3339("2026-12-12T10:15:30Z")
            .unwrap()
            .with_timezone(&chrono::Utc);
        let token = encode_cursor(created_at, id);
        let decoded = decode_cursor(&token).unwrap().unwrap();
        assert_eq!(decoded.0, created_at);
        assert_eq!(decoded.1, id);
        assert!(decode_cursor("not-a-token").is_err());
    }

    #[test]
    fn invalid_ids_are_rejected() {
        assert!(parse_id("not-a-uuid").is_err());
        assert!(parse_id(&Uuid::new_v4().to_string()).is_ok());
    }
}
