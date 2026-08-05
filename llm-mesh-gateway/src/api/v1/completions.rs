use axum::{http::StatusCode, routing::post, Router};

use crate::app_state::AppState;

/// Builds the V1 plain-text completions route group.
pub(super) fn router() -> Router<AppState> {
    return Router::new().route("/completions", post(create));
}

/// Handles a plain-text completion request.
///
/// Provider-backed inference will replace this placeholder in a later change.
async fn create() -> StatusCode {
    return StatusCode::NOT_IMPLEMENTED;
}
