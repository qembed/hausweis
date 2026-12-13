use std::{env, error::Error, sync::Arc};
use axum::{Json, Router, response::IntoResponse, routing::get};
use connectrpc::Router as ConnectRouter;
use hausweis_identity_service::{migrate, IdentityServiceImpl, jwks_document};
use hausweis_service_runtime::run_with_routes_and_connect_public_methods;
use sqlx::postgres::PgPoolOptions;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error + Send + Sync>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .json()
        .init();

    let migration_pool = PgPoolOptions::new()
        .max_connections(2)
        .connect(&env::var("MIGRATOR_DATABASE_URL")?)
        .await?;
    migrate(&migration_pool).await?;
    migration_pool.close().await;

    let application_pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&env::var("DATABASE_URL")?)
        .await?;
    let jwks_routes = Router::new().route("/.well-known/jwks.json", get(|| async {
        match jwks_document() {
            Ok(document) => Json(document).into_response(),
            Err(error) => {
                tracing::error!(%error, "JWKS unavailable");
                (axum::http::StatusCode::SERVICE_UNAVAILABLE, "JWKS unavailable").into_response()
            }
        }
    }));
    let connect_services = ConnectRouter::new()
        .add_service(Arc::new(IdentityServiceImpl::new(application_pool.clone())));
    let cleanup_pool = application_pool.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(300));
        loop {
            interval.tick().await;
            if let Err(error) = sqlx::query("DELETE FROM identity_notification_deliveries WHERE expires_at <= now() OR delivered_at IS NOT NULL")
                .execute(&cleanup_pool).await
            {
                tracing::error!(%error, "expired Identity notification delivery cleanup failed");
            }
            if let Err(error) = sqlx::query("DELETE FROM identity_auth_attempts WHERE window_started_at < now() - interval '1 day' OR (locked_until IS NOT NULL AND locked_until < now() - interval '1 hour')")
                .execute(&cleanup_pool).await
            {
                tracing::error!(%error, "expired Identity login throttle cleanup failed");
            }
            if let Err(error) = sqlx::query("DELETE FROM identity_sensitive_request_attempts WHERE window_started_at < now() - interval '2 days' AND (next_allowed_at IS NULL OR next_allowed_at < now() - interval '1 hour')")
                .execute(&cleanup_pool).await
            {
                tracing::error!(%error, "expired Identity sensitive-request throttle cleanup failed");
            }
            // Verification tokens expire after 24 hours; retain pending accounts
            // for a further 24-hour recovery window, then cascade-delete them.
            if let Err(error) = sqlx::query("DELETE FROM accounts WHERE status=1 AND updated_at < now() - interval '48 hours'")
                .execute(&cleanup_pool).await
            {
                tracing::error!(%error, "expired pending Identity account cleanup failed");
            }
            if let Err(error) = sqlx::query("DELETE FROM identity_verification_resend_limits WHERE window_started_at < now() - interval '2 days'")
                .execute(&cleanup_pool).await
            {
                tracing::error!(%error, "expired Identity verification resend limits cleanup failed");
            }
            if let Err(error) = sqlx::query("UPDATE sessions SET replacement_refresh_token_encrypted=NULL WHERE replaced_at < now() - interval '15 seconds' AND replacement_refresh_token_encrypted IS NOT NULL")
                .execute(&cleanup_pool).await
            {
                tracing::error!(%error, "expired refresh retry envelopes cleanup failed");
            }
        }
    });
    run_with_routes_and_connect_public_methods(
        "identity-service", application_pool,
        &env::var("HTTP_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".into()),
        jwks_routes, connect_services,
        &[
            "/.well-known/jwks.json",
            "/hausweis.identity.v1.IdentityService/Register",
            "/hausweis.identity.v1.IdentityService/Login",
            "/hausweis.identity.v1.IdentityService/RefreshSession",
            "/hausweis.identity.v1.IdentityService/Logout",
            "/hausweis.identity.v1.IdentityService/ResendVerification",
            "/hausweis.identity.v1.IdentityService/VerifyEmail",
            "/hausweis.identity.v1.IdentityService/RequestPasswordReset",
            "/hausweis.identity.v1.IdentityService/ResetPassword",
        ],
    ).await
}
