use axum::{http::StatusCode, routing::get, Router};

use crate::app_state::AppState;

pub fn router() -> Router<AppState> {
    Router::new().route("/models", get(list))
}

async fn list() -> StatusCode {
    StatusCode::NOT_IMPLEMENTED
}
