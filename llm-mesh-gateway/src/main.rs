mod api;
mod app_state;
mod health;
mod readiness;
mod routes;

use std::net::SocketAddr;

use app_state::AppState;
use routes::router;

/// Starts the llm-mesh gateway on port 8080.
#[tokio::main]
async fn main() {
    let app = router(AppState::default());
    let address = SocketAddr::from(([0, 0, 0, 0], 8080));
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .expect("gateway should bind to port 8080");

    axum::serve(listener, app)
        .await
        .expect("gateway server should run");
}
