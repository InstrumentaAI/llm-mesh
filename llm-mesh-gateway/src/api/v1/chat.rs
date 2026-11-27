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
    services::{AuthenticatedClient, RequestLimitContext, RequestLimitError, RoutedModel},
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
    let Json(request) = payload.map_err(|error| ApiError::InvalidJson(error.to_string()))?;
    request.validate().map_err(ApiError::InvalidRequest)?;

    let routed = state
        .policy_service()
        .route_model(&request.model, &request.model_fallbacks)
        .await?;
    execute_with_fallback(state, client.id, request, routed).await
}

/// Tries the primary Chat Completions target and each fallback in order.
async fn execute_with_fallback(
    state: AppState,
    client_id: uuid::Uuid,
    mut request: ChatCompletionRequest,
    routed: RoutedModel,
) -> Result<Response, ApiError> {
    let streaming = request.stream.unwrap_or(false);
    let mut limits_validated = false;
    let mut limit_context = None;
    let mut last_error = None;

    for target in routed.into_targets() {
        if let Err(error) = state
            .policy_service()
            .authorize_model(client_id, target.model_id)
        {
            last_error = Some(ApiError::Policy(error));
            continue;
        }

        let Some(provider) = state.provider(target.provider_id) else {
            last_error = Some(ApiError::ProviderNotConfigured(target.provider));
            continue;
        };

        if !limits_validated {
            // Budget validation only reads, while the rate-limit check counts the request. A
            // request rejected by its token budget must therefore not consume request capacity.
            limit_context = state
                .usage_limit_service()
                .validate_limits(client_id)
                .await?;
            state.rate_limit_service().check(client_id).await?;
            limits_validated = true;
        }

        // TODO(v2): Validate that the resolved model supports Chat Completions. V1 routes by
        // model name without enforcing endpoint-specific model capabilities.
        request.model = target.provider_model;

        if streaming {
            match provider.chat_completion_stream(&request).await {
                Ok(provider_stream) => {
                    return Ok(streaming_response(
                        state,
                        target.provider,
                        provider_stream,
                        limit_context,
                    ));
                }
                Err(error) => {
                    last_error = Some(ApiError::Provider(error));
                    continue;
                }
            }
        }

        match provider.chat_completion(&request).await {
            Ok(response) => {
                if let Some(limit_context) = limit_context {
                    let total_tokens = response
                        .total_tokens()
                        .ok_or(RequestLimitError::MissingUsage)?;
                    state
                        .usage_limit_service()
                        .update_usage(&limit_context, total_tokens)
                        .await?;
                }

                return Ok(Json(response).into_response());
            }
            Err(error) => last_error = Some(ApiError::Provider(error)),
        }
    }

    Err(last_error.unwrap_or_else(|| {
        ApiError::InvalidRequest("request did not resolve to a model target".to_owned())
    }))
}

fn streaming_response(
    state: AppState,
    provider: ProviderId,
    provider_stream: ChatCompletionEventStream,
    limit_context: Option<RequestLimitContext>,
) -> Response {
    let client_stream = provider_stream.filter_map(move |result| {
        let state = state.clone();
        let limit_context = limit_context.clone();
        async move {
            let event = match result {
                Ok(ChatCompletionStreamEvent::Delta(chunk)) => {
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
