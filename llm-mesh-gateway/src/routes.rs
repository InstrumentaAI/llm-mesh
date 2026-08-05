use axum::{routing::get, Router};

use crate::{api, app_state::AppState, health, readiness};

/// Composes the V1 data-plane API and operational endpoints.
pub fn router(state: AppState) -> Router {
    Router::new()
        .nest("/v1", api::v1::router())
        .route("/health", get(health::health))
        .route("/ready", get(readiness::ready))
        .with_state(state)
}
