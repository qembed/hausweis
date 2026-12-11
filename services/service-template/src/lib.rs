use axum::{Json, Router, routing::get};
use hausweis_rpc::{
    hausweis::infrastructure::v1::runtime_service_server::RuntimeService as RuntimeServiceTrait,
    proto::hausweis::infrastructure::v1::{
        CheckReadinessRequest, CheckReadinessResponse, GetRuntimeInfoRequest, GetRuntimeInfoResponse,
    },
};
use serde_json::{Value, json};
use sqlx::{PgPool, postgres::PgPoolOptions};
use tonic::{Request, Response, Status};

/// Reusable HTTP surface for health and readiness endpoints.
pub fn router() -> Router {
    Router::new().route("/healthz", get(healthz))
}

async fn healthz() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}

/// Each domain service owns its own pool and DATABASE_URL.
pub async fn connect_database(database_url: &str) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(10)
        .connect(database_url)
        .await
}

/// Minimal infrastructure gRPC implementation inherited by service skeletons.
#[derive(Clone, Copy, Debug, Default)]
pub struct RuntimeServiceImpl;

#[tonic::async_trait]
impl RuntimeServiceTrait for RuntimeServiceImpl {
    async fn get_runtime_info(
        &self,
        _request: Request<GetRuntimeInfoRequest>,
    ) -> Result<Response<GetRuntimeInfoResponse>, Status> {
        Ok(Response::new(GetRuntimeInfoResponse {
            service_name: "hausweis-service-template".to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            build_revision: option_env!("GIT_SHA").unwrap_or("unknown").to_owned(),
        }))
    }

    async fn check_readiness(
        &self,
        _request: Request<CheckReadinessRequest>,
    ) -> Result<Response<CheckReadinessResponse>, Status> {
        Ok(Response::new(CheckReadinessResponse {
            ready: true,
            message: "template has no external readiness dependencies".to_owned(),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hausweis_rpc::{
        hausweis::infrastructure::v1::runtime_service_server::RuntimeService,
        proto::hausweis::infrastructure::v1::CheckReadinessRequest,
    };

    #[tokio::test]
    async fn runtime_service_reports_readiness() {
        let response = RuntimeServiceImpl
            .check_readiness(Request::new(CheckReadinessRequest {}))
            .await
            .expect("readiness RPC succeeds");

        assert!(response.into_inner().ready);
    }
}
