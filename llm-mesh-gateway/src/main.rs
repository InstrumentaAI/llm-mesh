use std::net::SocketAddr;

use llm_mesh_gateway::{
    application::GatewayApplication,
    constant::{DEFAULT_HOST, DEFAULT_PORT},
};
use tracing_subscriber::EnvFilter;

/// Starts the llm-mesh gateway on port 8080.
#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let address = SocketAddr::from((DEFAULT_HOST, DEFAULT_PORT));
    let application = GatewayApplication::from_defaults(address)
        .await
        .expect("gateway dependencies should initialize");
    application.run().await.expect("gateway server should run");
}
