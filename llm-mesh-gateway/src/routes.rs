use axum::{routing::get, Router};

use crate::{
    api::v1::router as v1_router,
    app_state::AppState,
    health::health,
    readiness::ready,
};

/// Composes the V1 data-plane API and operational endpoints.
pub fn router(state: AppState) -> Router {
    return Router::new()
        .nest("/v1", v1_router())
        .route("/health", get(health))
        .route("/ready", get(ready))
        .with_state(state);
}
