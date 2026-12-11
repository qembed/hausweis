use std::{error::Error, net::SocketAddr, sync::Arc, time::{SystemTime, UNIX_EPOCH}};

use axum::{Json, Router as AxumRouter, body::Body, extract::State, http::{Request, StatusCode}, middleware::{from_fn_with_state, Next}, response::{IntoResponse, Response as HttpResponse}, routing::get};
use hausweis_auth_context::{JwtVerifier};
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
            ..Default::default()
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
                ..Default::default()
            }),
            Err(error) => Err(connectrpc::ConnectError::unavailable(format!(
                "database unavailable: {error}"
            ))),
        }
    }
}


async fn authenticate(
    State(verifier): State<JwtVerifier>,
    mut request: Request<Body>,
    next: Next,
) -> HttpResponse {
    let path = request.uri().path();
    if path == "/healthz" || path == "/readyz" { return next.run(request).await; }
    let token = request.headers().get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer "));
    let Some(token) = token else { return (StatusCode::UNAUTHORIZED, "missing bearer token").into_response(); };
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    match verifier.verify(token, now) {
        Ok(actor) => { request.extensions_mut().insert(actor); next.run(request).await }
        Err(error) => { tracing::warn!(%error, "JWT rejected"); (StatusCode::UNAUTHORIZED, "invalid bearer token").into_response() }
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
    run_with_routes_and_connect(service_name, pool, http_addr, extra_routes, ConnectRouter::new()).await
}

/// Runs the standard runtime endpoints plus caller-provided Connect services.
pub async fn run_with_routes_and_connect(
    service_name: &'static str,
    pool: PgPool,
    http_addr: &str,
    extra_routes: AxumRouter,
    connect_services: ConnectRouter,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let address: SocketAddr = http_addr.parse()?;
    let listener = TcpListener::bind(address).await?;

    let extra_routes: AxumRouter<HttpState> = extra_routes.with_state(());
    let connect_router = connect_services
        .add_service(Arc::new(RuntimeServiceImpl { service_name, pool: pool.clone() }));
    let app = AxumRouter::new()
        .route("/healthz", get(healthz))
        .route("/readyz", get(readyz))
        .merge(extra_routes)
        .with_state(HttpState { pool })
        .fallback_service(connect_router.into_axum_service());
    let app = if std::env::var("AUTH_REQUIRED").as_deref() == Ok("true") {
        let jwks = std::env::var("AUTH_JWKS_JSON")?;
        let verifier = JwtVerifier::from_jwks_json(&jwks, std::env::var("AUTH_ISSUER")?, std::env::var("AUTH_AUDIENCE")?)?;
        app.layer(from_fn_with_state(verifier, authenticate))
    } else { app };

    tracing::info!(service_name, %address, "starting ConnectRPC domain service");
    axum::serve(listener, app).await?;
    Ok(())
}