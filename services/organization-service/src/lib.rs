use buffa::Message;
use buffa_types::google::protobuf::Timestamp;
use connectrpc::{ConnectError, RequestContext, Response, ServiceRequest, ServiceResult};
use hausweis_auth_context::VerifiedActorContext;
use hausweis_proto::proto::hausweis::organization::v1::{
    AcceptInvitationRequest, AcceptInvitationResponse, CreateOrganizationRequest,
    CreateOrganizationResponse, InviteMemberRequest, InviteMemberResponse,
    ListMembershipsRequest, ListMembershipsResponse, OrganizationCreatedPayload,
    OrganizationKind, OrganizationService, RevokeInvitationRequest, RevokeInvitationResponse,
};
use sqlx::{PgPool, Row};
use uuid::Uuid;

pub async fn migrate(pool: &PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!("./migrations").run(pool).await
}

#[derive(Clone)]
pub struct OrganizationServiceImpl {
    pool: PgPool,
}

impl OrganizationServiceImpl {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    async fn create_organization(
        &self,
        owner_user_id: Uuid,
        request: CreateOrganizationRequest,
    ) -> ServiceResult<CreateOrganizationResponse> {
        let display_name = request.display_name.trim();
        if display_name.is_empty() || display_name.len() > 160 {
            return Err(ConnectError::invalid_argument(
                "display_name must be between 1 and 160 bytes",
            ));
        }

        let kind = request.kind;
        let kind_db_value = organization_kind_db_value(kind)?;

        let registration_number = request.registration_number.trim();
        if registration_number.len() > 64 {
            return Err(ConnectError::invalid_argument(
                "registration_number must not exceed 64 bytes",
            ));
        }
        let registration_number = (!registration_number.is_empty()).then_some(registration_number);

        let organization_id = Uuid::new_v4();
        let membership_id = Uuid::new_v4();
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|error| internal_db_error(error, "begin organization creation"))?;

        let row = sqlx::query(
            "INSERT INTO organizations (id, display_name, kind, registration_number, created_by_user_id) VALUES ($1, $2, $3, $4, $5) RETURNING created_at",
        )
        .bind(organization_id)
        .bind(display_name)
        .bind(kind_db_value)
        .bind(registration_number)
        .bind(owner_user_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|error| internal_db_error(error, "insert organization"))?;

        let created_at: chrono::DateTime<chrono::Utc> = row
            .try_get("created_at")
            .map_err(|error| internal_db_error(error, "read organization creation time"))?;

        sqlx::query(
            "INSERT INTO memberships (id, organization_id, user_id, status) VALUES ($1, $2, $3, 1)",
        )
        .bind(membership_id)
        .bind(organization_id)
        .bind(owner_user_id)
        .execute(&mut *tx)
        .await
        .map_err(|error| internal_db_error(error, "create owner membership"))?;

        let event = OrganizationCreatedPayload {
            organization_id: organization_id.to_string(),
            owner_user_id: owner_user_id.to_string(),
            display_name: display_name.to_owned(),
            kind,
            created_at: Some(Timestamp::from_unix_secs(created_at.timestamp())).into(),
            ..Default::default()
        };
        sqlx::query(
            "INSERT INTO outbox_events (id, event_type, event_version, payload) VALUES ($1, 'organization.created', 1, $2)",
        )
        .bind(Uuid::new_v4())
        .bind(event.encode_to_vec())
        .execute(&mut *tx)
        .await
        .map_err(|error| internal_db_error(error, "write organization-created outbox event"))?;

        tx.commit()
            .await
            .map_err(|error| internal_db_error(error, "commit organization creation"))?;

        Response::ok(CreateOrganizationResponse {
            organization_id: organization_id.to_string(),
            created_at: Some(Timestamp::from_unix_secs(created_at.timestamp())).into(),
            ..Default::default()
        })
    }
}

fn organization_kind_db_value(
    kind: buffa::EnumValue<OrganizationKind>,
) -> Result<i16, ConnectError> {
    match kind.to_i32() {
        1 => Ok(1), // COMPANY
        2 => Ok(2), // SOLE_PROPRIETOR
        _ => Err(ConnectError::invalid_argument(
            "organization kind must be COMPANY or SOLE_PROPRIETOR",
        )),
    }
}

#[allow(refining_impl_trait)]
impl OrganizationService for OrganizationServiceImpl {
    async fn create_organization(
        &self,
        context: RequestContext,
        request: ServiceRequest<'_, CreateOrganizationRequest>,
    ) -> ServiceResult<CreateOrganizationResponse> {
        let actor = context
            .extensions()
            .get::<VerifiedActorContext>()
            .ok_or_else(|| ConnectError::unauthenticated("authenticated actor context is missing"))?;
        let owner_user_id = Uuid::parse_str(&actor.subject)
            .map_err(|_| ConnectError::unauthenticated("authenticated subject is not a user UUID"))?;

        let request = CreateOrganizationRequest {
            display_name: request.display_name.to_string(),
            kind: request.kind,
            registration_number: request.registration_number.to_string(),
            ..Default::default()
        };
        self.create_organization(owner_user_id, request).await
    }

    async fn invite_member(
        &self,
        _context: RequestContext,
        _request: ServiceRequest<'_, InviteMemberRequest>,
    ) -> ServiceResult<InviteMemberResponse> {
        Err(ConnectError::unimplemented("InviteMember is not implemented yet"))
    }

    async fn accept_invitation(
        &self,
        _context: RequestContext,
        _request: ServiceRequest<'_, AcceptInvitationRequest>,
    ) -> ServiceResult<AcceptInvitationResponse> {
        Err(ConnectError::unimplemented("AcceptInvitation is not implemented yet"))
    }

    async fn revoke_invitation(
        &self,
        _context: RequestContext,
        _request: ServiceRequest<'_, RevokeInvitationRequest>,
    ) -> ServiceResult<RevokeInvitationResponse> {
        Err(ConnectError::unimplemented("RevokeInvitation is not implemented yet"))
    }

    async fn list_memberships(
        &self,
        _context: RequestContext,
        _request: ServiceRequest<'_, ListMembershipsRequest>,
    ) -> ServiceResult<ListMembershipsResponse> {
        Err(ConnectError::unimplemented("ListMemberships is not implemented yet"))
    }
}

fn internal_db_error(error: sqlx::Error, operation: &'static str) -> ConnectError {
    tracing::error!(%error, operation, "Organization database operation failed");
    ConnectError::internal("Organization operation failed")
}

#[cfg(test)]
mod tests {
    use super::organization_kind_db_value;
    use buffa::EnumValue;
    use hausweis_proto::proto::hausweis::organization::v1::OrganizationKind;

    #[test]
    fn supported_organization_kinds_match_the_database_constraint() {
        assert!(matches!(
            organization_kind_db_value(EnumValue::from(
                OrganizationKind::ORGANIZATION_KIND_COMPANY,
            )),
            Ok(1),
        ));
        assert!(matches!(
            organization_kind_db_value(EnumValue::from(
                OrganizationKind::ORGANIZATION_KIND_SOLE_PROPRIETOR,
            )),
            Ok(2),
        ));
        assert!(organization_kind_db_value(EnumValue::from(0)).is_err());
        assert!(organization_kind_db_value(EnumValue::from(99)).is_err());
    }
}
