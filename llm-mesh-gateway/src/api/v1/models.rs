use axum::{Router, http::StatusCode, routing::get};

use crate::app_state::AppState;

/// Builds the V1 model-discovery route group.
pub(super) fn router() -> Router<AppState> {
    return Router::new().route("/models", get(list));
}

/// Lists models and aliases available through the gateway.
///
/// Model-registry integration will replace this placeholder in a later change.
async fn list() -> StatusCode {
    return StatusCode::NOT_IMPLEMENTED;
}
