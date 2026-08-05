use axum::{http::StatusCode, routing::post, Router};

use crate::app_state::AppState;

/// Builds the V1 embeddings route group.
pub(super) fn router() -> Router<AppState> {
    return Router::new().route("/embeddings", post(create));
}

/// Handles an embeddings request.
///
/// Provider-backed embedding generation will replace this placeholder later.
async fn create() -> StatusCode {
    return StatusCode::NOT_IMPLEMENTED;
}
