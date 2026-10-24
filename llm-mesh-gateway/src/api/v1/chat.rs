use std::{convert::Infallible, time::Duration};

use axum::{
    Extension, Json, Router,
    extract::{State, rejection::JsonRejection},
    response::{
        IntoResponse, Response,
        sse::{Event, KeepAlive, Sse},
    },
    routing::post,
};
use futures_util::StreamExt;
use serde_json::json;

use crate::{
    app_state::AppState,
    providers::{
        ProviderError, ProviderErrorKind, ProviderEventStream, ProviderId, ProviderStreamEvent,
    },
    services::{AuthenticatedClient, UsageError},
};

use super::models::{ChatCompletionApiError, ChatCompletionRequest};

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
) -> Result<Response, ChatCompletionApiError> {
    let Json(mut request) =
        payload.map_err(|error| ChatCompletionApiError::InvalidJson(error.to_string()))?;
    request
        .validate()
        .map_err(ChatCompletionApiError::InvalidRequest)?;

    let routed = state
        .policy_service()
        .route_model(&request.model, &request.model_fallbacks)
        .await?;
    request.model = routed.provider_model;

    // A routed provider with no adapter is a gateway misconfiguration, not a bad request.
    let provider =
        state
            .provider(routed.provider)
            .ok_or(ChatCompletionApiError::ProviderNotConfigured(
                routed.provider,
            ))?;

    if request.stream.unwrap_or(false) {
        let provider_stream = provider.chat_completion_stream(&request).await?;
        return Ok(streaming_response(routed.provider, provider_stream));
    }

    let quota = state.usage_service().validate_quota(client.id).await?;
    let response = provider.chat_completion(&request).await?;

    if let Some(quota) = quota {
        let total_tokens = response.total_tokens().ok_or(UsageError::MissingUsage)?;
        state
            .usage_service()
            .update_quota(&quota, total_tokens)
            .await?;
    }

    Ok(Json(response).into_response())
}

fn streaming_response(provider: ProviderId, provider_stream: ProviderEventStream) -> Response {
    let client_stream = provider_stream.filter_map(move |result| async move {
        let event = match result {
            Ok(ProviderStreamEvent::Delta(chunk)) => match serde_json::to_string(&chunk) {
                Ok(chunk) => Event::default().data(chunk),
                Err(error) => stream_error_event(ProviderError::new(
                    ProviderErrorKind::Unknown,
                    provider,
                    None,
                    format!("failed to encode stream chunk: {error}"),
                )),
            },
            Ok(ProviderStreamEvent::Usage(usage)) => {
                tracing::debug!(usage = %usage, "received provider stream usage");
                return None;
            }
            Ok(ProviderStreamEvent::Done) => Event::default().data("[DONE]"),
            Err(error) => stream_error_event(error),
        };

        Some(Ok::<Event, Infallible>(event))
    });

    Sse::new(client_stream)
        .keep_alive(
            KeepAlive::new()
                .interval(Duration::from_secs(15))
                .text("keep-alive"),
        )
        .into_response()
}

fn stream_error_event(error: ProviderError) -> Event {
    Event::default().data(
        json!({
            "error": {
                "message": error.message,
                "type": "provider_error",
                "code": error.status.map(|status| status.to_string()),
            }
        })
        .to_string(),
    )
}
