use std::{env, error::Error, sync::Arc};

use connectrpc::Router as ConnectRouter;
use hausweis_house_passport_service::{HousePassportServiceImpl, migrate};
use hausweis_service_runtime::run_with_routes_and_connect_method_policies;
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
    let connect_services = ConnectRouter::new().add_service(Arc::new(
        HousePassportServiceImpl::new(application_pool.clone()),
    ));
    run_with_routes_and_connect_method_policies(
        "house-passport-service",
        application_pool,
        &env::var("HTTP_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".into()),
        axum::Router::new(),
        connect_services,
        &[],
        &[
            "/hausweis.passport.v1.HousePassportService/CreatePassport",
            "/hausweis.passport.v1.HousePassportService/GetPassport",
            "/hausweis.passport.v1.HousePassportService/ListMyPassports",
            "/hausweis.passport.v1.HousePassportService/UpdatePassport",
            "/hausweis.passport.v1.HousePassportService/ArchivePassport",
        ],
    )
    .await
}
