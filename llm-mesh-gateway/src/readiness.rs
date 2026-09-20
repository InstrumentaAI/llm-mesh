use axum::{extract::State, http::StatusCode};

use crate::app_state::AppState;

/// Reports whether the gateway can accept inference traffic.
///
/// Readiness becomes successful after all registered configuration loaders complete.
pub async fn ready(State(state): State<AppState>) -> StatusCode {
    if state.is_configuration_ready() {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    }
}
