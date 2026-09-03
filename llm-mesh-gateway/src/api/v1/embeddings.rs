use axum::{Router, http::StatusCode, routing::post};

use crate::app_state::AppState;

/// Builds the V1 embeddings route group.
pub(super) fn router() -> Router<AppState> {
    Router::new().route("/embeddings", post(create))
}

/// Handles an embeddings request.
///
/// Provider-backed embedding generation will replace this placeholder later.
async fn create() -> StatusCode {
    StatusCode::NOT_IMPLEMENTED
}
