use axum::{http::StatusCode, routing::post, Router};

use crate::app_state::AppState;

pub fn router() -> Router<AppState> {
    Router::new().route("/chat/completions", post(create))
}

async fn create() -> StatusCode {
    StatusCode::NOT_IMPLEMENTED
}
