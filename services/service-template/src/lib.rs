use std::sync::Arc;

use axum::{Json, Router as AxumRouter, routing::get};
use connectrpc::{
    RequestContext, Response, Router as ConnectRouter, ServiceRequest, ServiceResult,
};
use hausweis_rpc::{
    hausweis::infrastructure::v1::RuntimeService as RuntimeServiceTrait,
    proto::hausweis::infrastructure::v1::{
        CheckReadinessRequest, CheckReadinessResponse, GetRuntimeInfoRequest,
        GetRuntimeInfoResponse,
    },
};
use serde_json::{Value, json};
use sqlx::{PgPool, postgres::PgPoolOptions};

/// Each domain service owns its own pool and DATABASE_URL.
pub async fn connect_database(database_url: &str) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(10)
        .connect(database_url)
        .await
}

/// Minimal infrastructure ConnectRPC implementation inherited by service skeletons.
#[derive(Clone, Copy, Debug, Default)]
pub struct RuntimeServiceImpl;

#[allow(refining_impl_trait)]
impl RuntimeServiceTrait for RuntimeServiceImpl {
    async fn get_runtime_info(
        &self,
        _context: RequestContext,
        _request: ServiceRequest<'_, GetRuntimeInfoRequest>,
    ) -> ServiceResult<GetRuntimeInfoResponse> {
        Response::ok(GetRuntimeInfoResponse {
            service_name: "hausweis-service-template".to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            build_revision: option_env!("GIT_SHA").unwrap_or("unknown").to_owned(),
            ..Default::default()
        })
    }

    async fn check_readiness(
        &self,
        _context: RequestContext,
        _request: ServiceRequest<'_, CheckReadinessRequest>,
    ) -> ServiceResult<CheckReadinessResponse> {
        Response::ok(CheckReadinessResponse {
            ready: true,
            message: "template has no external readiness dependencies".to_owned(),
            ..Default::default()
        })
    }
}

/// Health endpoints and generated ConnectRPC routes share one HTTP listener.
pub fn router() -> AxumRouter {
    let connect_router =
        ConnectRouter::new().add_service(Arc::new(RuntimeServiceImpl));
    AxumRouter::new()
        .route("/healthz", get(healthz))
        .fallback_service(connect_router.into_axum_service())
}

async fn healthz() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}
