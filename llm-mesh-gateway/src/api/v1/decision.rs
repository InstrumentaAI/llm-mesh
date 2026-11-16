use axum::{Router, http::StatusCode, routing::post};

use crate::app_state::AppState;

/// Builds the V1 Decisions API route group.
pub(super) fn router() -> Router<AppState> {
    Router::new().route("/decisions", post(create))
}

/// Reserves the Decisions API endpoint until provider dispatch is implemented.
async fn create() -> StatusCode {
    StatusCode::NOT_IMPLEMENTED
}
