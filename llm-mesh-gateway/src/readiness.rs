use axum::{extract::State, http::StatusCode};

use crate::app_state::AppState;

/// Reports whether the gateway can accept inference traffic.
///
/// Readiness requires both the initial configuration load and a reachable usage store.
pub async fn ready(State(state): State<AppState>) -> StatusCode {
    if !state.is_configuration_ready() {
        return StatusCode::SERVICE_UNAVAILABLE;
    }

    match state.request_limit_service().check_readiness().await {
        Ok(()) => StatusCode::OK,
        Err(_) => StatusCode::SERVICE_UNAVAILABLE,
    }
}
