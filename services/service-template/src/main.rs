use std::{env, error::Error, net::SocketAddr};

use hausweis_service_template::{router, RuntimeServiceImpl};
use hausweis_rpc::hausweis::infrastructure::v1::runtime_service_server::RuntimeServiceServer;
use tokio::net::TcpListener;
use tonic::transport::Server;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error + Send + Sync>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .json()
        .init();

    let http_address = env::var("HTTP_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".to_owned());
    let grpc_address: SocketAddr = env::var("GRPC_ADDR")
        .unwrap_or_else(|_| "0.0.0.0:9090".to_owned())
        .parse()?;

    let http_listener = TcpListener::bind(&http_address).await?;
    tracing::info!(%http_address, %grpc_address, "Starting hAusWeis service template");

    let http_server = async {
        axum::serve(http_listener, router()).await?;
        Ok::<(), Box<dyn Error + Send + Sync>>(())
    };
    let grpc_server = async {
        Server::builder()
            .add_service(RuntimeServiceServer::new(RuntimeServiceImpl))
            .serve(grpc_address)
            .await?;
        Ok::<(), Box<dyn Error + Send + Sync>>(())
    };

    tokio::try_join!(http_server, grpc_server)?;
    Ok(())
}
