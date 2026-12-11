use std::{env, error::Error, net::SocketAddr};

use hausweis_service_template::router;
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error + Send + Sync>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .json()
        .init();

    let address: SocketAddr = env::var("HTTP_ADDR")
        .unwrap_or_else(|_| "0.0.0.0:8080".to_owned())
        .parse()?;
    let listener = TcpListener::bind(address).await?;
    tracing::info!(%address, "starting hAusWeis ConnectRPC service template");
    axum::serve(listener, router()).await?;
    Ok(())
}
