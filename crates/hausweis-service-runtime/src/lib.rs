use std::{
    collections::HashSet,
    error::Error,
    net::SocketAddr,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use axum::{
    Json, Router as AxumRouter,
    body::Body,
    extract::State,
    http::{HeaderName, HeaderValue, Request, StatusCode},
    middleware::{from_fn, from_fn_with_state, Next},
    response::{IntoResponse, Response as HttpResponse},
    routing::get,
};
use connectrpc::{
    RequestContext, Response, Router as ConnectRouter, ServiceRequest, ServiceResult,
};
use hausweis_auth_context::JwtVerifier;
use hausweis_rpc::{
    hausweis::infrastructure::v1::RuntimeService as RuntimeServiceTrait,
    proto::hausweis::infrastructure::v1::{
        CheckReadinessRequest, CheckReadinessResponse, GetRuntimeInfoRequest,
        GetRuntimeInfoResponse,
    },
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tokio::{net::TcpListener, time::timeout};
use tracing::Instrument;
use tower_http::limit::RequestBodyLimitLayer;
use uuid::Uuid;

#[derive(Clone)]
struct HttpState {
    pool: PgPool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RequestId(pub String);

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
            Err(error) => Err(readiness_unavailable_error(error)),
        }
    }
}

/// Runtime RPCs every service serves; they are authenticated like any protected method.
const RUNTIME_METHODS: [&str; 2] = [
    "/hausweis.infrastructure.v1.RuntimeService/GetRuntimeInfo",
    "/hausweis.infrastructure.v1.RuntimeService/CheckReadiness",
];

#[derive(Clone)]
struct AuthState {
    verifier: JwtVerifier,
    /// Every path that may reach the router; anything else is rejected with 404.
    allowed_paths: Arc<HashSet<String>>,
    /// Subset of `allowed_paths` that skips JWT verification.
    public_paths: Arc<HashSet<String>>,
}

async fn request_context(mut request: Request<Body>, next: Next) -> HttpResponse {
    let request_id = request
        .headers()
        .get("x-request-id")
        .and_then(|value| value.to_str().ok())
        .filter(|value| valid_request_id(value))
        .map(str::to_owned)
        .unwrap_or_else(|| Uuid::new_v4().to_string());

    request.extensions_mut().insert(RequestId(request_id.clone()));

    let method = request.method().clone();
    // Exclude query parameters: URLs can contain credentials or other sensitive values.
    let path = request.uri().path().to_owned();
    let span = tracing::info_span!(
        "http.request",
        request_id = %request_id,
        method = %method,
        path = %path,
    );

    async move {
        let mut response = next.run(request).await;
        response.headers_mut().insert(
            HeaderName::from_static("x-request-id"),
            HeaderValue::from_str(&request_id).expect("generated or validated request ID is a header value"),
        );
        tracing::info!(status = response.status().as_u16(), "request completed");
        response
    }
    .instrument(span)
    .await
}

fn valid_request_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
}


const MAX_REQUEST_BODY_BYTES: usize = 1_048_576;
const MAX_REQUEST_DEADLINE: Duration = Duration::from_secs(30);

async fn enforce_deadline(request: Request<Body>, next: Next) -> HttpResponse {
    let requested = request
        .headers()
        .get("connect-timeout-ms")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok())
        .map(Duration::from_millis);
    let deadline = requested
        .map(|requested| requested.min(MAX_REQUEST_DEADLINE))
        .unwrap_or(MAX_REQUEST_DEADLINE);

    match timeout(deadline, next.run(request)).await {
        Ok(response) => response,
        Err(_) => {
            tracing::warn!("request deadline exceeded; downstream future cancelled");
            (
                StatusCode::GATEWAY_TIMEOUT,
                [
                    (axum::http::header::CONTENT_TYPE, "application/json"),
                    (axum::http::HeaderName::from_static("connect-protocol-version"), "1"),
                ],
                axum::Json(json!({
                    "code": "deadline_exceeded",
                    "message": "request deadline exceeded"
                })),
            )
                .into_response()
        }
    }
}

async fn authenticate(
    axum::extract::State(state): axum::extract::State<AuthState>,
    mut request: Request<Body>,
    next: Next,
) -> HttpResponse {
    let path = request.uri().path();
    if path == "/healthz" || path == "/readyz" {
        return next.run(request).await;
    }
    // Default deny: a path nobody declared never reaches the router, and is rejected
    // before authentication so the response does not reveal whether it exists.
    if !state.allowed_paths.contains(path) {
        return not_found();
    }
    if state.public_paths.contains(path) {
        return next.run(request).await;
    }
    let token = request
        .headers()
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "));
    let Some(token) = token else {
        return connect_unauthenticated("missing bearer token");
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    match state.verifier.verify(token, now) {
        Ok(actor) => {
            request.extensions_mut().insert(actor);
            next.run(request).await
        }
        Err(error) => {
            tracing::warn!(%error, "JWT rejected");
            connect_unauthenticated("invalid bearer token")
        }
    }
}

fn not_found() -> HttpResponse {
    (StatusCode::NOT_FOUND, "not found").into_response()
}

/// Policies are exact absolute paths: no prefixes, wildcards, queries or trailing slashes,
/// and a method cannot be public and protected at once.
fn validate_method_policies(
    public_paths: &[&str],
    protected_paths: &[&str],
) -> Result<(), &'static str> {
    for path in public_paths.iter().chain(protected_paths) {
        if !path.starts_with('/') || path.ends_with('/') || path.contains(['*', '?', '#']) {
            return Err("RPC method policies must contain exact absolute paths");
        }
    }
    if public_paths
        .iter()
        .any(|path| protected_paths.contains(path))
    {
        return Err("an RPC method cannot be both public and protected");
    }
    Ok(())
}

/// Returns `(allowed, public)`: runtime methods are always allowed (authenticated).
fn build_path_sets(
    public_paths: &[&str],
    protected_paths: &[&str],
) -> (HashSet<String>, HashSet<String>) {
    let allowed = RUNTIME_METHODS
        .iter()
        .chain(public_paths)
        .chain(protected_paths)
        .map(|path| (*path).to_owned())
        .collect();
    let public = public_paths.iter().map(|path| (*path).to_owned()).collect();
    (allowed, public)
}

fn connect_unauthenticated(message: &str) -> HttpResponse {
    let body = serde_json::json!({"code":"unauthenticated","message":message});
    (
        StatusCode::UNAUTHORIZED,
        [
            (axum::http::header::CONTENT_TYPE, "application/json"),
            (axum::http::HeaderName::from_static("connect-protocol-version"), "1"),
        ],
        axum::Json(body),
    )
        .into_response()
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
    run_with_routes_and_connect(
        service_name,
        pool,
        http_addr,
        extra_routes,
        ConnectRouter::new(),
    )
    .await
}

/// Runs the standard runtime endpoints; caller-provided RPC methods are denied by default.
/// A service that serves its own methods must declare them through
/// [`run_with_routes_and_connect_method_policies`].
pub async fn run_with_routes_and_connect(
    service_name: &'static str,
    pool: PgPool,
    http_addr: &str,
    extra_routes: AxumRouter,
    connect_services: ConnectRouter,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    run_with_routes_and_connect_method_policies(
        service_name,
        pool,
        http_addr,
        extra_routes,
        connect_services,
        &[],
        &[],
    )
    .await
}

/// Entry point for services whose declared methods are all public (no JWT required).
/// Only the exact `public_paths` are routable besides the runtime methods.
pub async fn run_with_routes_and_connect_public_methods(
    service_name: &'static str,
    pool: PgPool,
    http_addr: &str,
    extra_routes: AxumRouter,
    connect_services: ConnectRouter,
    public_paths: &[&str],
) -> Result<(), Box<dyn Error + Send + Sync>> {
    run_with_routes_and_connect_method_policies(
        service_name,
        pool,
        http_addr,
        extra_routes,
        connect_services,
        public_paths,
        &[],
    )
    .await
}

/// Only exact paths in `public_paths` or `protected_paths` are routable (plus the runtime
/// methods). Public paths bypass JWT verification; protected paths require a verified
/// bearer token. Every other path is rejected with 404 before it reaches the router, so
/// a method implemented but not declared here is not exposed.
pub async fn run_with_routes_and_connect_method_policies(
    service_name: &'static str,
    pool: PgPool,
    http_addr: &str,
    extra_routes: AxumRouter,
    connect_services: ConnectRouter,
    public_paths: &[&str],
    protected_paths: &[&str],
) -> Result<(), Box<dyn Error + Send + Sync>> {
    validate_method_policies(public_paths, protected_paths)?;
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
    // AUTH_REQUIRED is intentionally ignored: authentication is fail-closed.
    let jwks = std::env::var("AUTH_JWKS_JSON")?;
    let verifier = JwtVerifier::from_jwks_json(
        &jwks,
        std::env::var("AUTH_ISSUER")?,
        std::env::var("AUTH_AUDIENCE")?,
    )?;
    let (allowed_paths, public_paths) = build_path_sets(public_paths, protected_paths);
    let app = app
        .layer(RequestBodyLimitLayer::new(MAX_REQUEST_BODY_BYTES))
        .layer(from_fn_with_state(
            AuthState {
                verifier,
                allowed_paths: Arc::new(allowed_paths),
                public_paths: Arc::new(public_paths),
            },
            authenticate,
        ))
        // This outer layer runs for authenticated and rejected requests alike.
        .layer(from_fn(enforce_deadline))
        .layer(from_fn(request_context));

    tracing::info!(service_name, %address, "starting ConnectRPC domain service");
    axum::serve(listener, app).await?;
    Ok(())
}

/// Maps an unexpected implementation failure to a stable, non-sensitive
/// Connect error. Only static service/operation labels are emitted to logs.
pub fn internal_error(service: &'static str, operation: &'static str) -> connectrpc::ConnectError {
    tracing::error!(service, operation, "internal RPC operation failed");
    connectrpc::ConnectError::internal("internal server error")
}

/// Maps a temporary dependency failure without exposing provider or infrastructure
/// details to the caller.
pub fn unavailable_error(
    service: &'static str,
    operation: &'static str,
) -> connectrpc::ConnectError {
    tracing::warn!(service, operation, "RPC dependency is unavailable");
    connectrpc::ConnectError::unavailable("service temporarily unavailable")
}

/// Standard mapping for database failures. SQLx error text is deliberately not
/// logged here because it can contain connection details or query context.
pub fn database_error<E>(
    _error: E,
    service: &'static str,
    operation: &'static str,
) -> connectrpc::ConnectError {
    internal_error(service, operation)
}

fn readiness_unavailable_error(_error: sqlx::Error) -> connectrpc::ConnectError {
    unavailable_error("service-runtime", "database readiness")
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::to_bytes, http::Request, middleware::from_fn, routing::get};
    use tower::ServiceExt;

    async fn request_id_echo(request: Request<Body>) -> String {
        request
            .extensions()
            .get::<RequestId>()
            .map(|request_id| request_id.0.clone())
            .unwrap_or_default()
    }

    fn request_id_app() -> AxumRouter {
        AxumRouter::new()
            .route("/", get(request_id_echo))
            .layer(from_fn(request_context))
    }

    #[tokio::test]
    async fn request_id_is_propagated_to_handler_and_response() {
        let response = request_id_app()
            .oneshot(
                Request::builder()
                    .uri("/")
                    .header("x-request-id", "edge-request_123")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.headers()["x-request-id"], "edge-request_123");
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert_eq!(body.as_ref(), b"edge-request_123");
    }

    #[tokio::test]
    async fn invalid_request_id_is_replaced_with_generated_id() {
        let response = request_id_app()
            .oneshot(
                Request::builder()
                    .uri("/")
                    .header("x-request-id", "contains spaces")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        let response_id = response.headers()["x-request-id"].to_str().unwrap().to_owned();
        assert!(Uuid::parse_str(&response_id).is_ok());
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert_eq!(body.as_ref(), response_id.as_bytes());
    }

    #[test]
    fn request_id_validation_rejects_empty_long_and_unsafe_values() {
        assert!(!valid_request_id(""));
        assert!(!valid_request_id(&"a".repeat(129)));
        assert!(!valid_request_id("id\nforged"));
        assert!(valid_request_id("edge-123_abc.def"));
    }


    #[tokio::test]
    async fn deadline_returns_gateway_timeout_and_cancels_handler_future() {
        use std::sync::atomic::{AtomicBool, Ordering};

        let cancelled = Arc::new(AtomicBool::new(false));
        let handler_cancelled = Arc::clone(&cancelled);
        let app = AxumRouter::new()
            .route(
                "/",
                get(move || {
                    let cancelled = Arc::clone(&handler_cancelled);
                    async move {
                        struct DropGuard(Arc<AtomicBool>);
                        impl Drop for DropGuard {
                            fn drop(&mut self) {
                                self.0.store(true, Ordering::SeqCst);
                            }
                        }
                        let _guard = DropGuard(cancelled);
                        std::future::pending::<()>().await;
                        "unreachable"
                    }
                }),
            )
            .layer(from_fn(enforce_deadline));

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/")
                    .header("connect-timeout-ms", "10")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::GATEWAY_TIMEOUT);
        assert!(cancelled.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn oversized_request_body_is_rejected() {
        let app = AxumRouter::new()
            .route("/", axum::routing::post(|body: axum::body::Bytes| async move {
                let _ = body;
                StatusCode::OK
            }))
            .layer(RequestBodyLimitLayer::new(4));

        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/")
                    .header("content-length", "5")
                    .body(Body::from("12345"))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
    }

    #[test]
    fn internal_error_mapping_uses_a_stable_safe_message() {
        let error = internal_error("organization", "insert organization").to_string();
        assert!(error.contains("internal server error"));
        assert!(!error.contains("insert organization"));
        assert!(!error.contains("postgres://"));
    }

    #[test]
    fn database_error_mapping_does_not_expose_driver_details() {
        let error = database_error(
            "postgres://user:password@db.internal:5432/hausweis",
            "organization",
            "insert organization",
        )
        .to_string();
        assert!(error.contains("internal server error"));
        assert!(!error.contains("postgres://"));
        assert!(!error.contains("password"));
        assert!(!error.contains("db.internal"));
    }

    #[test]
    fn unavailable_error_mapping_uses_a_stable_safe_message() {
        let error = unavailable_error("identity", "sign access token").to_string();
        assert!(error.contains("service temporarily unavailable"));
        assert!(!error.contains("sign access token"));
    }

    #[test]
    fn readiness_error_does_not_expose_database_details() {
        let internal_error = sqlx::Error::Protocol(
            "connection to postgres://db.internal:5432/hausweis failed".to_owned(),
        );

        let client_error = readiness_unavailable_error(internal_error).to_string();

        assert!(client_error.contains("service temporarily unavailable"));
        assert!(!client_error.contains("postgres://"));
        assert!(!client_error.contains("db.internal"));
        assert!(!client_error.contains("5432"));
    }
}

#[cfg(test)]
mod auth_context_tests {
    use super::*;
    use axum::{
        body::{to_bytes, Body},
        http::{Request, StatusCode},
        routing::get,
    };
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
    use ring::{
        rand::SystemRandom,
        signature::{Ed25519KeyPair, KeyPair},
    };
    use serde_json::json;
    use tower::ServiceExt;

    fn signed_token() -> (JwtVerifier, String) {
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
        let key = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
        let encode = |bytes: &[u8]| URL_SAFE_NO_PAD.encode(bytes);
        let jwks = json!({
            "keys": [{
                "kty": "OKP",
                "crv": "Ed25519",
                "alg": "EdDSA",
                "use": "sig",
                "kid": "test-key",
                "x": encode(key.public_key().as_ref())
            }]
        }).to_string();
        let verifier = JwtVerifier::from_jwks_json(&jwks, "issuer", "api").unwrap();
        let header = encode(br#"{ "alg":"EdDSA","typ":"JWT","kid":"test-key" }"#);
        let claims = encode(json!({
            "sub": "verified-user",
            "iss": "issuer",
            "aud": "api",
            "exp": u64::MAX
        }).to_string().as_bytes());
        let message = format!("{header}.{claims}");
        let signature = encode(key.sign(message.as_bytes()).as_ref());
        (verifier, format!("{message}.{signature}"))
    }

    async fn actor_echo(request: Request<Body>) -> String {
        request
            .extensions()
            .get::<hausweis_auth_context::VerifiedActorContext>()
            .map(|actor| actor.subject.clone())
            .unwrap_or_default()
    }

    fn app_with_policies(
        verifier: JwtVerifier,
        public_paths: &[&str],
        protected_paths: &[&str],
    ) -> AxumRouter {
        let (allowed_paths, public_paths) = build_path_sets(public_paths, protected_paths);
        let mut router = AxumRouter::new();
        for path in allowed_paths.iter() {
            router = router.route(path, get(actor_echo));
        }
        // Mirrors the production fallback: paths nobody registered still reach the layer.
        router.fallback(actor_echo).layer(from_fn_with_state(
            AuthState {
                verifier,
                allowed_paths: Arc::new(allowed_paths),
                public_paths: Arc::new(public_paths),
            },
            authenticate,
        ))
    }

    fn app(verifier: JwtVerifier) -> AxumRouter {
        app_with_policies(verifier, &[], &["/rpc"])
    }

    async fn status_of(app: AxumRouter, path: &str, token: Option<&str>) -> StatusCode {
        let mut request = Request::builder().uri(path);
        if let Some(token) = token {
            request = request.header("authorization", format!("Bearer {token}"));
        }
        app.oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap()
            .status()
    }

    #[tokio::test]
    async fn forged_actor_headers_cannot_override_verified_jwt_subject() {
        let (verifier, token) = signed_token();
        let response = app(verifier)
            .oneshot(
                Request::builder()
                    .uri("/rpc")
                    .header("authorization", format!("Bearer {token}"))
                    .header("x-actor-id", "attacker")
                    .header("x-user-id", "attacker")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert_eq!(body.as_ref(), b"verified-user");
    }

    #[tokio::test]
    async fn forged_actor_headers_without_bearer_token_are_unauthenticated() {
        let (verifier, _) = signed_token();
        let response = app(verifier)
            .oneshot(
                Request::builder()
                    .uri("/rpc")
                    .header("x-actor-id", "attacker")
                    .header("x-user-id", "attacker")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[test]
    fn only_exactly_declared_rpc_methods_are_allowed() {
        let (allowed, public) = build_path_sets(
            &["/hausweis.identity.v1.IdentityService/Login"],
            &["/hausweis.organization.v1.OrganizationService/CreateOrganization"],
        );
        assert!(allowed.contains("/hausweis.identity.v1.IdentityService/Login"));
        assert!(
            allowed.contains("/hausweis.organization.v1.OrganizationService/CreateOrganization")
        );
        assert!(allowed.contains(RUNTIME_METHODS[0]));
        assert!(!allowed.contains("/hausweis.identity.v1.IdentityService/Unknown"));
        assert!(!allowed.contains("/hausweis.organization.v1.OrganizationService/ListMemberships"));
        assert!(
            !allowed.contains("/hausweis.organization.v1.OrganizationService/CreateOrganization/")
        );
        assert!(public.contains("/hausweis.identity.v1.IdentityService/Login"));
        assert!(
            !public.contains("/hausweis.organization.v1.OrganizationService/CreateOrganization")
        );
        assert!(
            !public.contains(RUNTIME_METHODS[0]),
            "runtime methods stay authenticated"
        );
    }

    #[test]
    fn policy_rejects_overlaps_and_non_exact_paths() {
        assert!(validate_method_policies(&["/svc/Public"], &["/svc/Protected"]).is_ok());
        assert!(validate_method_policies(&["/.well-known/jwks.json"], &[]).is_ok());
        assert!(validate_method_policies(&["/svc/Same"], &["/svc/Same"]).is_err());
        for bad in [
            "/svc/*",
            "/svc/Method/",
            "svc/Method",
            "/svc/Method?x=1",
            "/svc/Method#x",
        ] {
            assert!(validate_method_policies(&[bad], &[]).is_err(), "{bad}");
            assert!(validate_method_policies(&[], &[bad]).is_err(), "{bad}");
        }
    }

    #[test]
    fn empty_policy_denies_all_domain_methods() {
        let (allowed, public) = build_path_sets(&[], &[]);
        assert_eq!(allowed.len(), RUNTIME_METHODS.len());
        assert!(public.is_empty());
    }

    #[tokio::test]
    async fn undeclared_paths_are_not_found_before_authentication() {
        let (verifier, token) = signed_token();
        let make = || app_with_policies(verifier.clone(), &["/svc/Public"], &["/svc/Protected"]);

        for path in [
            "/svc/Unknown",
            "/svc/Protected/",
            "/svc/protected",
            "/svc/Protected%2F",
            "/",
        ] {
            assert_eq!(
                status_of(make(), path, None).await,
                StatusCode::NOT_FOUND,
                "{path}"
            );
            assert_eq!(
                status_of(make(), path, Some(&token)).await,
                StatusCode::NOT_FOUND,
                "{path}"
            );
        }
    }

    #[tokio::test]
    async fn declared_methods_follow_their_policy() {
        let (verifier, token) = signed_token();
        let make = || app_with_policies(verifier.clone(), &["/svc/Public"], &["/svc/Protected"]);

        assert_eq!(status_of(make(), "/svc/Public", None).await, StatusCode::OK);
        assert_eq!(
            status_of(make(), "/svc/Protected", None).await,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            status_of(make(), "/svc/Protected", Some(&token)).await,
            StatusCode::OK
        );
        assert_eq!(
            status_of(make(), RUNTIME_METHODS[1], None).await,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            status_of(make(), RUNTIME_METHODS[1], Some(&token)).await,
            StatusCode::OK
        );
    }

    #[tokio::test]
    async fn health_endpoints_bypass_the_allowlist() {
        let (verifier, _) = signed_token();
        let make = || app_with_policies(verifier.clone(), &[], &[]);

        assert_eq!(status_of(make(), "/healthz", None).await, StatusCode::OK);
        assert_eq!(status_of(make(), "/readyz", None).await, StatusCode::OK);
    }
}
