use std::{error::Error, net::SocketAddr, sync::Arc};

use axum::{Json, Router as AxumRouter, extract::State, http::StatusCode, routing::get};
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
use sqlx::PgPool;
use tokio::net::TcpListener;

#[derive(Clone)]
struct HttpState {
    pool: PgPool,
}

async fn healthz() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}

async fn readyz(State(state): State<HttpState>) -> (StatusCode, Json<Value>) {
    match sqlx::query("SELECT 1").execute(&state.pool).await {
        Ok(_) => (StatusCode::OK, Json(json!({ "status": "ready" }))),
        Err(error) => {
            tracing::error!(%error, "database readiness check failed");
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({ "status": "not_ready" })),
            )
        }
    }
}

#[derive(Clone)]
struct RuntimeServiceImpl {
    service_name: &'static str,
    pool: PgPool,
}

#[allow(refining_impl_trait)]
impl RuntimeServiceTrait for RuntimeServiceImpl {
    async fn get_runtime_info(
        &self,
        _context: RequestContext,
        _request: ServiceRequest<'_, GetRuntimeInfoRequest>,
    ) -> ServiceResult<GetRuntimeInfoResponse> {
        Response::ok(GetRuntimeInfoResponse {
            service_name: self.service_name.to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            build_revision: option_env!("GIT_SHA").unwrap_or("unknown").to_owned(),
        })
    }

    async fn check_readiness(
        &self,
        _context: RequestContext,
        _request: ServiceRequest<'_, CheckReadinessRequest>,
    ) -> ServiceResult<CheckReadinessResponse> {
        match sqlx::query("SELECT 1").execute(&self.pool).await {
            Ok(_) => Response::ok(CheckReadinessResponse {
                ready: true,
                message: "database connection is healthy".into(),
            }),
            Err(error) => Err(connectrpc::ConnectError::unavailable(format!(
                "database unavailable: {error}"
            ))),
        }
    }
}

/// One HTTP listener serves health/readiness and ConnectRPC endpoints.
pub async fn run(
    service_name: &'static str,
    pool: PgPool,
    http_addr: &str,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    run_with_routes(service_name, pool, http_addr, AxumRouter::new()).await
}

pub async fn run_with_routes(
    service_name: &'static str,
    pool: PgPool,
    http_addr: &str,
    extra_routes: AxumRouter,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let address: SocketAddr = http_addr.parse()?;
    let listener = TcpListener::bind(address).await?;

    let connect_router = ConnectRouter::new()
        .add_service(Arc::new(RuntimeServiceImpl { service_name, pool: pool.clone() }));
    let app = AxumRouter::new()
        .route("/healthz", get(healthz))
        .route("/readyz", get(readyz))
        .merge(extra_routes)
        .with_state(HttpState { pool })
        .fallback_service(connect_router.into_axum_service());

    tracing::info!(service_name, %address, "starting ConnectRPC domain service");
    axum::serve(listener, app).await?;
    Ok(())
}
