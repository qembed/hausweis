use std::{env, error::Error};
use axum::{Json, Router, response::IntoResponse, routing::get};

use hausweis_service_runtime::run_with_routes;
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
    hausweis_identity_service::migrate(&migration_pool).await?;
    migration_pool.close().await;

    let application_pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&env::var("DATABASE_URL")?)
        .await?;
    let jwks_routes = Router::new().route("/.well-known/jwks.json", get(|| async {
        match hausweis_identity_service::jwks_document() {
            Ok(document) => Json(document).into_response(),
            Err(error) => { tracing::error!(%error, "JWKS unavailable"); (axum::http::StatusCode::SERVICE_UNAVAILABLE, "JWKS unavailable").into_response() }
        }
    }));
    run_with_routes(
        "identity-service",
        application_pool,
        &env::var("HTTP_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".into()),
        jwks_routes,
    )
    .await
}
