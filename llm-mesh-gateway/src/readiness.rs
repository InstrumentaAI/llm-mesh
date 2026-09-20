use axum::extract::State;
use axum::http::StatusCode;

use crate::app_state::AppState;

/// Reports whether the gateway can accept inference traffic.
///
/// Readiness requires the usage store dependency (Redis) to be reachable.
pub async fn ready(State(state): State<AppState>) -> StatusCode {
    match state.usage_service().check_readiness().await {
        Ok(()) => StatusCode::OK,
        Err(_) => StatusCode::SERVICE_UNAVAILABLE,
    }
}
