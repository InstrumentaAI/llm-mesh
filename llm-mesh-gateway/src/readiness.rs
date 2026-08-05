use axum::http::StatusCode;

/// Reports whether the gateway can accept inference traffic.
///
/// Dependency checks, such as Redis connectivity, belong here as they are
/// introduced. The skeleton has no required external dependencies yet.
pub async fn ready() -> StatusCode {
    return StatusCode::OK;
}
