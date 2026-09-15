use axum::{Router, middleware, routing::get};

use crate::{
    api::v1::router as v1_router, app_state::AppState, health::health,
    middleware::require_client_authentication, readiness::ready,
};

/// Composes the V1 data-plane API and operational endpoints.
pub fn router(state: AppState) -> Router {
    let protected_v1 = v1_router().route_layer(middleware::from_fn_with_state(
        state.clone(),
        require_client_authentication,
    ));

    Router::new()
        .nest("/v1", protected_v1)
        .route("/health", get(health))
        .route("/ready", get(ready))
        .with_state(state)
}
