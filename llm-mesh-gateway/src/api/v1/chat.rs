use axum::{
    Json, Router,
    extract::{State, rejection::JsonRejection},
    http::HeaderMap,
    routing::post,
};

use crate::app_state::AppState;

use super::models::{ChatCompletionApiError, ChatCompletionRequest, ChatCompletionResponse};

/// Builds the V1 chat-completions route group.
pub(super) fn router() -> Router<AppState> {
    Router::new().route("/chat/completions", post(create))
}

/// Handles a chat-completions request.
///
async fn create(
    State(state): State<AppState>,
    headers: HeaderMap,
    payload: Result<Json<ChatCompletionRequest>, JsonRejection>,
) -> Result<Json<ChatCompletionResponse>, ChatCompletionApiError> {
    let Json(request) =
        payload.map_err(|error| ChatCompletionApiError::InvalidJson(error.to_string()))?;
    request
        .validate()
        .map_err(ChatCompletionApiError::InvalidRequest)?;

    state
        .authentication_service()
        .authenticate(&headers)
        .await?;
    let routed = state.policy_service().route(request).await?;

    if state.provider().name() != routed.provider {
        return Err(ChatCompletionApiError::InvalidRequest(format!(
            "provider '{}' is not configured",
            routed.provider.as_str()
        )));
    }

    let response = state.provider().chat_completion(&routed.request).await?;
    state
        .usage_service()
        .track_chat_completion(&routed.request, &response)
        .await?;

    Ok(Json(response))
}
