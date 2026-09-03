use axum::{Router, http::StatusCode, routing::post};

use crate::app_state::AppState;

/// Builds the V1 chat-completions route group.
pub(super) fn router() -> Router<AppState> {
    Router::new().route("/chat/completions", post(create))
}

/// Handles a chat-completions request.
///
/// Provider-backed inference will replace this placeholder in a later change.
async fn create() -> StatusCode {
    StatusCode::NOT_IMPLEMENTED
}
