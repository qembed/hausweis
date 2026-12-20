use std::{env, error::Error, sync::Arc};

use connectrpc::Router as ConnectRouter;
use hausweis_construction_project_service::{ConstructionProjectServiceImpl, migrate};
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
        ConstructionProjectServiceImpl::new(application_pool.clone()),
    ));

    run_with_routes_and_connect_method_policies(
        "construction-project-service",
        application_pool,
        &env::var("HTTP_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".into()),
        axum::Router::new(),
        connect_services,
        &[],
        &[
            "/hausweis.construction_project.v1.ConstructionProjectService/CreateConstructionProject",
            "/hausweis.construction_project.v1.ConstructionProjectService/GetConstructionProject",
            "/hausweis.construction_project.v1.ConstructionProjectService/ListMyConstructionProjects",
            "/hausweis.construction_project.v1.ConstructionProjectService/PublishProjectBaseline",
            "/hausweis.construction_project.v1.ConstructionProjectService/GetProjectBaseline",
        ],
    )
    .await
}
