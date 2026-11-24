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
        ChatCompletionEventStream, ChatCompletionStreamEvent, ProviderError, ProviderErrorKind,
        ProviderId,
    },
    services::{AuthenticatedClient, RequestLimitContext, RequestLimitError},
};

use super::models::{ApiError, ChatCompletionRequest};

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
) -> Result<Response, ApiError> {
    let Json(mut request) = payload.map_err(|error| ApiError::InvalidJson(error.to_string()))?;
    request.validate().map_err(ApiError::InvalidRequest)?;
    let requested_model = request.model.clone();

    let routed = state
        .policy_service()
        .route_model(&request.model, &request.model_fallbacks)
        .await?;
    // TODO(v2): Validate that the resolved model supports Chat Completions. V1 routes by model
    // name without enforcing endpoint-specific model capabilities.
    request.model = routed.provider_model;

    // A routed provider with no adapter is a gateway misconfiguration, not a bad request.
    let provider = state
        .provider(routed.provider)
        .ok_or(ApiError::ProviderNotConfigured(routed.provider))?;

    // Budget first: it only reads. The rate check counts the request, and a request the budget
    // rejects must not count (rate-limiting RFC §2.2).
    let limit_context = state
        .usage_limit_service()
        .validate_limits(client.id)
        .await?;
    state.rate_limit_service().check(client.id).await?;
    if request.stream.unwrap_or(false) {
        let provider_stream = provider.chat_completion_stream(&request).await?;
        return Ok(streaming_response(
            state,
            routed.provider,
            provider_stream,
            requested_model,
            limit_context,
        ));
    }

    let mut response = provider.chat_completion(&request).await?;
    response.model = requested_model;

    if let Some(limit_context) = limit_context {
        let total_tokens = response
            .total_tokens()
            .ok_or(RequestLimitError::MissingUsage)?;
        state
            .usage_limit_service()
            .update_usage(&limit_context, total_tokens)
            .await?;
    }

    Ok(Json(response).into_response())
}

fn streaming_response(
    state: AppState,
    provider: ProviderId,
    provider_stream: ChatCompletionEventStream,
    requested_model: String,
    limit_context: Option<RequestLimitContext>,
) -> Response {
    let client_stream = provider_stream.filter_map(move |result| {
        let state = state.clone();
        let requested_model = requested_model.clone();
        let limit_context = limit_context.clone();
        async move {
            let event = match result {
                Ok(ChatCompletionStreamEvent::Delta(mut chunk)) => {
                    chunk.model = requested_model;
                    match serde_json::to_string(&chunk) {
                        Ok(chunk) => Event::default().data(chunk),
                        Err(error) => stream_error_event(ProviderError::new(
                            ProviderErrorKind::Unknown,
                            provider,
                            None,
                            format!("failed to encode stream chunk: {error}"),
                        )),
                    }
                }
                Ok(ChatCompletionStreamEvent::Usage(total_tokens)) => {
                    if let Some(limit_context) = limit_context.as_ref()
                        && let Err(error) = state
                            .usage_limit_service()
                            .update_usage(limit_context, total_tokens)
                            .await
                    {
                        return Some(Ok::<Event, Infallible>(usage_error_event(error)));
                    }
                    return None;
                }
                Ok(ChatCompletionStreamEvent::Done) => Event::default().data("[DONE]"),
                Err(error) => stream_error_event(error),
            };

            Some(Ok::<Event, Infallible>(event))
        }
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

/// Builds an SSE error event when streamed usage cannot be recorded.
fn usage_error_event(error: RequestLimitError) -> Event {
    Event::default().data(
        json!({
            "error": {
                "message": error.to_string(),
                "type": "usage_error",
                "code": null,
            }
        })
        .to_string(),
    )
}
