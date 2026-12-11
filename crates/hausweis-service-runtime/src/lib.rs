use std::{error::Error, net::SocketAddr};

use axum::{Json, Router, extract::State, http::StatusCode, routing::get};
use hausweis_rpc::{
    hausweis::infrastructure::v1::runtime_service_server::{
        RuntimeService as RuntimeServiceTrait, RuntimeServiceServer,
    },
    proto::hausweis::infrastructure::v1::{
        CheckReadinessRequest, CheckReadinessResponse, GetRuntimeInfoRequest,
        GetRuntimeInfoResponse,
    },
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tokio::net::TcpListener;
use tonic::{Request, Response, Status, transport::Server};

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

#[tonic::async_trait]
impl RuntimeServiceTrait for RuntimeServiceImpl {
    async fn get_runtime_info(
        &self,
        _request: Request<GetRuntimeInfoRequest>,
    ) -> Result<Response<GetRuntimeInfoResponse>, Status> {
        Ok(Response::new(GetRuntimeInfoResponse {
            service_name: self.service_name.to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            build_revision: option_env!("GIT_SHA").unwrap_or("unknown").to_owned(),
        }))
    }

    async fn check_readiness(
        &self,
        _request: Request<CheckReadinessRequest>,
    ) -> Result<Response<CheckReadinessResponse>, Status> {
        match sqlx::query("SELECT 1").execute(&self.pool).await {
            Ok(_) => Ok(Response::new(CheckReadinessResponse {
                ready: true,
                message: "database connection is healthy".into(),
            })),
            Err(error) => Err(Status::unavailable(format!(
                "database unavailable: {error}"
            ))),
        }
    }
}

pub async fn run(
    service_name: &'static str,
    pool: PgPool,
    http_addr: &str,
    grpc_addr: &str,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let grpc_addr: SocketAddr = grpc_addr.parse()?;
    let http_listener = TcpListener::bind(http_addr).await?;
    let router = Router::new()
        .route("/healthz", get(healthz))
        .route("/readyz", get(readyz))
        .with_state(HttpState { pool: pool.clone() });
    let grpc_service = RuntimeServiceServer::new(RuntimeServiceImpl { service_name, pool });

    tracing::info!(service_name, %http_addr, %grpc_addr, "starting domain service");
    let http_server = async {
        axum::serve(http_listener, router).await?;
        Ok::<(), Box<dyn Error + Send + Sync>>(())
    };
    let grpc_server = async {
        Server::builder()
            .add_service(grpc_service)
            .serve(grpc_addr)
            .await?;
        Ok::<(), Box<dyn Error + Send + Sync>>(())
    };

    tokio::try_join!(http_server, grpc_server)?;
    Ok(())
}
