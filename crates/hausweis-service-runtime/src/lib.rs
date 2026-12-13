use std::{collections::HashSet, error::Error, net::SocketAddr, sync::Arc, time::{SystemTime, UNIX_EPOCH}};

use axum::{Json, Router as AxumRouter, body::Body, extract::State, http::{Request, StatusCode}, middleware::{from_fn_with_state, Next}, response::{IntoResponse, Response as HttpResponse}, routing::get};
use hausweis_auth_context::JwtVerifier;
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

const RUNTIME_METHODS: [&str; 2] = [
    "/hausweis.infrastructure.v1.RuntimeService/GetRuntimeInfo",
    "/hausweis.infrastructure.v1.RuntimeService/CheckReadiness",
];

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
            Err(error) => {
                tracing::error!(%error, "ConnectRPC readiness check failed");
                Err(connectrpc::ConnectError::unavailable(
                    "service dependency is not ready",
                ))
            }
        }
    }
}

#[derive(Clone)]
struct AuthState {
    verifier: JwtVerifier,
    allowed_paths: Arc<HashSet<String>>,
    public_paths: Arc<HashSet<String>>,
}

async fn authenticate(
    State(state): State<AuthState>,
    mut request: Request<Body>,
    next: Next,
) -> HttpResponse {
    let path = request.uri().path();
    if path == "/healthz" || path == "/readyz" {
        return next.run(request).await;
    }
    if !state.allowed_paths.contains(path) {
        return not_found();
    }
    if state.public_paths.contains(path) {
        return next.run(request).await;
    }

    let token = request.headers().get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer "));
    let Some(token) = token else { return connect_unauthenticated("missing bearer token"); };
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    match state.verifier.verify(token, now) {
        Ok(actor) => { request.extensions_mut().insert(actor); next.run(request).await }
        Err(error) => { tracing::warn!(%error, "JWT rejected"); connect_unauthenticated("invalid bearer token") }
    }
}

fn not_found() -> HttpResponse {
    (StatusCode::NOT_FOUND, "not found").into_response()
}

fn connect_unauthenticated(message: &str) -> HttpResponse {
    let body = serde_json::json!({"code":"unauthenticated","message":message});
    (StatusCode::UNAUTHORIZED, [(axum::http::header::CONTENT_TYPE, "application/json"), (axum::http::HeaderName::from_static("connect-protocol-version"), "1")], axum::Json(body)).into_response()
}

fn validate_method_policies(public_paths: &[&str], protected_paths: &[&str]) -> Result<(), &'static str> {
    for path in public_paths.iter().chain(protected_paths.iter()) {
        if !path.starts_with('/') || path.ends_with('/') || path.contains('*') || path.contains('?') {
            return Err("RPC method policies must contain exact absolute paths");
        }
    }
    if public_paths.iter().any(|path| protected_paths.contains(path)) {
        return Err("an RPC method cannot be both public and protected");
    }
    Ok(())
}

fn build_path_sets(public_paths: &[&str], protected_paths: &[&str]) -> (HashSet<String>, HashSet<String>) {
    let mut allowed: HashSet<String> = RUNTIME_METHODS.iter().map(|path| (*path).to_owned()).collect();
    allowed.extend(public_paths.iter().map(|path| (*path).to_owned()));
    allowed.extend(protected_paths.iter().map(|path| (*path).to_owned()));
    let public = public_paths.iter().map(|path| (*path).to_owned()).collect();
    (allowed, public)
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

/// Runs the standard runtime endpoints; caller-provided RPC methods are denied by default.
pub async fn run_with_routes_and_connect(
    service_name: &'static str, pool: PgPool, http_addr: &str,
    extra_routes: AxumRouter, connect_services: ConnectRouter,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    run_with_routes_and_connect_method_policies(
        service_name, pool, http_addr, extra_routes, connect_services, &[], &[],
    ).await
}

/// Backwards-compatible entry point for services whose declared methods are all public.
pub async fn run_with_routes_and_connect_public_methods(
    service_name: &'static str, pool: PgPool, http_addr: &str,
    extra_routes: AxumRouter, connect_services: ConnectRouter, public_paths: &[&str],
) -> Result<(), Box<dyn Error + Send + Sync>> {
    run_with_routes_and_connect_method_policies(
        service_name, pool, http_addr, extra_routes, connect_services, public_paths, &[],
    ).await
}

/// Only exact paths in public_paths or protected_paths are routable.
/// Public paths bypass JWT; protected paths require a verified bearer token.
/// Every other ConnectRPC path is denied before reaching the Connect router.
pub async fn run_with_routes_and_connect_method_policies(
    service_name: &'static str, pool: PgPool, http_addr: &str,
    extra_routes: AxumRouter, connect_services: ConnectRouter,
    public_paths: &[&str], protected_paths: &[&str],
) -> Result<(), Box<dyn Error + Send + Sync>> {
    validate_method_policies(public_paths, protected_paths)?;\n    let address: SocketAddr = http_addr.parse()?;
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

    // AUTH_REQUIRED is intentionally ignored: authentication is fail-closed.
    let jwks = std::env::var("AUTH_JWKS_JSON")?;
    let verifier = JwtVerifier::from_jwks_json(&jwks, std::env::var("AUTH_ISSUER")?, std::env::var("AUTH_AUDIENCE")?)?;
    let (allowed_paths, public_paths) = build_path_sets(public_paths, protected_paths);
    let app = app.layer(from_fn_with_state(
        AuthState {
            verifier,
            allowed_paths: Arc::new(allowed_paths),
            public_paths: Arc::new(public_paths),
        },
        authenticate,
    ));

    tracing::info!(service_name, %address, "starting ConnectRPC domain service");
    axum::serve(listener, app).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_exactly_declared_rpc_methods_are_allowed() {
        let (allowed, public) = build_path_sets(
            &["/hausweis.identity.v1.IdentityService/Login"],
            &["/hausweis.organization.v1.OrganizationService/CreateOrganization"],
        );
        assert!(allowed.contains("/hausweis.identity.v1.IdentityService/Login"));
        assert!(allowed.contains("/hausweis.organization.v1.OrganizationService/CreateOrganization"));
        assert!(allowed.contains(RUNTIME_METHODS[0]));
        assert!(!allowed.contains("/hausweis.identity.v1.IdentityService/Unknown"));
        assert!(!allowed.contains("/hausweis.organization.v1.OrganizationService/ListMemberships"));
        assert!(!allowed.contains("/hausweis.organization.v1.OrganizationService/CreateOrganization/"));
        assert!(public.contains("/hausweis.identity.v1.IdentityService/Login"));
        assert!(!public.contains("/hausweis.organization.v1.OrganizationService/CreateOrganization"));
    }

    #[test]
    fn policy_rejects_overlaps_and_non_exact_paths() {
        assert!(validate_method_policies(&["/svc/Public"], &["/svc/Protected"]).is_ok());
        assert!(validate_method_policies(&["/svc/Same"], &["/svc/Same"]).is_err());
        assert!(validate_method_policies(&["/svc/*"], &[]).is_err());
        assert!(validate_method_policies(&["/svc/Method/"], &[]).is_err());
        assert!(validate_method_policies(&["svc/Method"], &[]).is_err());
    }

    #[test]
    fn empty_policy_denies_all_domain_methods() {
        let (allowed, public) = build_path_sets(&[], &[]);
        assert_eq!(allowed.len(), RUNTIME_METHODS.len());
        assert!(public.is_empty());
    }
}
