<<<<<<< HEAD
use axum::{extract::State, http::StatusCode};

use crate::app_state::AppState;
=======
use axum::extract::State;
use axum::http::StatusCode;
>>>>>>> main

use crate::app_state::AppState;

/// Reports whether the gateway can accept inference traffic.
///
<<<<<<< HEAD
/// Readiness becomes successful after all registered configuration loaders complete.
pub async fn ready(State(state): State<AppState>) -> StatusCode {
    if state.is_configuration_ready() {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
=======
/// Readiness requires the usage store dependency (Redis) to be reachable.
pub async fn ready(State(state): State<AppState>) -> StatusCode {
    match state.usage_service().check_readiness().await {
        Ok(()) => StatusCode::OK,
        Err(_) => StatusCode::SERVICE_UNAVAILABLE,
>>>>>>> main
    }
}
