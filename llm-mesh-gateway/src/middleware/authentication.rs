use axum::{
    Json,
    extract::{Request, State},
    http::{StatusCode, header::WWW_AUTHENTICATE},
    middleware::Next,
    response::{IntoResponse, Response},
};
use serde_json::json;

use crate::app_state::AppState;

/// Authenticates a data-plane request and attaches its client identity.
pub async fn require_client_authentication(
    State(state): State<AppState>,
    mut request: Request,
    next: Next,
) -> Response {
    match state
        .authentication_service()
        .authenticate(request.headers())
        .await
    {
        Ok(client) => {
            request.extensions_mut().insert(client);
            next.run(request).await
        }
        Err(_) => (
            StatusCode::UNAUTHORIZED,
            [(WWW_AUTHENTICATE, "Bearer")],
            Json(json!({
                "error": {
                    "message": "authentication credentials are missing or invalid",
                    "type": "authentication_error",
                    "param": null,
                    "code": "invalid_api_key"
                }
            })),
        )
            .into_response(),
    }
}
