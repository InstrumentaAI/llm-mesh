use std::net::SocketAddr;

use llm_mesh_gateway::{
    app_state::AppState,
    constant::{DEFAULT_HOST, DEFAULT_PORT},
    routes::router,
};
use tracing::info;
use tracing_subscriber::EnvFilter;

/// Starts the llm-mesh gateway on port 8080.
#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let state = AppState::from_defaults()
        .await
        .expect("usage store should initialize");
    let app = router(state);
    let address = SocketAddr::from((DEFAULT_HOST, DEFAULT_PORT));
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .expect("gateway should bind to port 8080");

    info!(
        bind_address = %address.ip(),
        port = address.port(),
        "llm-mesh gateway started"
    );

    axum::serve(listener, app)
        .await
        .expect("gateway server should run");
}
