use axum::{
    Extension, Json, Router,
    extract::{State, rejection::JsonRejection},
    routing::post,
};

use crate::{
    app_state::AppState,
    services::{AuthenticatedClient, UsageError},
};

use super::models::{ChatCompletionApiError, ChatCompletionRequest, ChatCompletionResponse};

/// Builds the V1 chat-completions route group.
pub(super) fn router() -> Router<AppState> {
    Router::new().route("/chat/completions", post(create))
}

/// Handles a chat-completions request.
///
async fn create(
    State(state): State<AppState>,
    Extension(client): Extension<AuthenticatedClient>,
    payload: Result<Json<ChatCompletionRequest>, JsonRejection>,
) -> Result<Json<ChatCompletionResponse>, ChatCompletionApiError> {
    let Json(request) =
        payload.map_err(|error| ChatCompletionApiError::InvalidJson(error.to_string()))?;
    request
        .validate()
        .map_err(ChatCompletionApiError::InvalidRequest)?;

    let routed = state.policy_service().route(request).await?;

    // A routed provider with no adapter is a gateway misconfiguration, not a bad request.
    let provider =
        state
            .provider(routed.provider)
            .ok_or(ChatCompletionApiError::ProviderNotConfigured(
                routed.provider,
            ))?;

    let quota = state.usage_service().validate_quota(client.id).await?;
    let response = provider.chat_completion(&routed.request).await?;

    if let Some(quota) = quota {
        let total_tokens = response.total_tokens().ok_or(UsageError::MissingUsage)?;
        state
            .usage_service()
            .update_quota(&quota, total_tokens)
            .await?;
    }

    Ok(Json(response))
}
