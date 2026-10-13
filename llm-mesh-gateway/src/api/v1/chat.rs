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
use futures_util::{StreamExt, stream};
use serde_json::json;

use crate::{
    app_state::AppState,
    providers::{
        ProviderError, ProviderErrorKind, ProviderEventStream, ProviderId, ProviderStreamEvent,
    },
    services::AuthenticatedClient,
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
    Extension(_client): Extension<AuthenticatedClient>,
    payload: Result<Json<ChatCompletionRequest>, JsonRejection>,
) -> Result<Response, ChatCompletionApiError> {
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

    if routed.request.stream.unwrap_or(false) {
        let provider_stream = provider.chat_completion_stream(&routed.request).await?;
        return Ok(streaming_response(routed.provider, provider_stream));
    }

    let response = provider.chat_completion(&routed.request).await?;
    state
        .usage_service()
        .track_chat_completion(&routed.request, &response)
        .await?;

    Ok(Json(response).into_response())
}

struct StreamingResponseState {
    provider: ProviderId,
    provider_stream: ProviderEventStream,
    finished: bool,
}

fn streaming_response(provider: ProviderId, provider_stream: ProviderEventStream) -> Response {
    let state = StreamingResponseState {
        provider,
        provider_stream,
        finished: false,
    };
    let client_stream = stream::unfold(state, |mut state| async move {
        loop {
            if state.finished {
                return None;
            }

            match state.provider_stream.next().await {
                Some(Ok(ProviderStreamEvent::Delta(chunk))) => {
                    let event = match serde_json::to_string(&chunk) {
                        Ok(chunk) => Event::default().data(chunk),
                        Err(error) => {
                            state.finished = true;
                            stream_error_event(ProviderError::new(
                                ProviderErrorKind::Unknown,
                                state.provider,
                                None,
                                format!("failed to encode stream chunk: {error}"),
                            ))
                        }
                    };
                    return Some((Ok::<Event, Infallible>(event), state));
                }
                Some(Ok(ProviderStreamEvent::Usage(usage))) => {
                    tracing::debug!(usage = %usage, "received provider stream usage");
                }
                Some(Ok(ProviderStreamEvent::Done)) => {
                    state.finished = true;
                    return Some((
                        Ok::<Event, Infallible>(Event::default().data("[DONE]")),
                        state,
                    ));
                }
                Some(Err(error)) => {
                    state.finished = true;
                    return Some((Ok::<Event, Infallible>(stream_error_event(error)), state));
                }
                None => {
                    return None;
                }
            }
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
