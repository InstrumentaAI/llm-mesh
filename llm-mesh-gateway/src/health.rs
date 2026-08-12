use axum::http::StatusCode;

/// Reports whether the gateway process is alive and can respond to HTTP.
pub async fn health() -> StatusCode {
    return StatusCode::OK;
}
