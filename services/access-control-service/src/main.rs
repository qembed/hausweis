use std::{env, error::Error};

use hausweis_service_runtime::run;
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

    // Migrations use a separate DDL-capable credential. Runtime queries use the
    // restricted application role configured by DATABASE_URL.
    let migration_pool = PgPoolOptions::new()
        .max_connections(2)
        .connect(&env::var("MIGRATOR_DATABASE_URL")?)
        .await?;
    hausweis_access_control_service::migrate(&migration_pool).await?;
    migration_pool.close().await;

    let application_pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&env::var("DATABASE_URL")?)
        .await?;
    run(
        "access-control-service",
        application_pool,
        &env::var("HTTP_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".into()),
        &env::var("GRPC_ADDR").unwrap_or_else(|_| "0.0.0.0:9090".into()),
    )
    .await
}
