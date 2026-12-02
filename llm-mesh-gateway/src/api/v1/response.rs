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
use serde_json::{Value, json};

use crate::{
    app_state::AppState,
    providers::{ProviderError, ProviderErrorKind, ProviderId, ResponseEventStream},
    services::{AuthenticatedClient, RequestLimitContext, RequestLimitError, RoutedModel},
};

use super::models::{ApiError, ResponseRequest};

/// Builds the V1 Responses API route group.
pub(super) fn router() -> Router<AppState> {
    Router::new().route("/responses", post(create))
}

/// Handles buffered and streaming Responses API requests.
async fn create(
    State(state): State<AppState>,
    Extension(client): Extension<AuthenticatedClient>,
    payload: Result<Json<ResponseRequest>, JsonRejection>,
) -> Result<Response, ApiError> {
    let Json(mut request) = payload.map_err(|error| ApiError::InvalidJson(error.to_string()))?;
    request.validate().map_err(ApiError::InvalidRequest)?;

    let routed = state
        .policy_service()
        .route_model(&request.model, &request.model_fallbacks)
        .await?;
    execute_with_fallback(state, client.id, &mut request, routed).await
}

/// Tries the primary Responses API target and each fallback in order.
async fn execute_with_fallback(
    state: AppState,
    client_id: uuid::Uuid,
    request: &mut ResponseRequest,
    routed: RoutedModel,
) -> Result<Response, ApiError> {
    let streaming = request.stream.unwrap_or(false);
    let primary_provider_id = routed.provider_id;
    let has_previous_response = request.previous_response_id.is_some();
    let mut limits_validated = false;
    let mut limit_context = None;
    let mut last_error = None;

    for target in routed.into_targets() {
        // A previous response ID belongs to the provider connection that created it, so a
        // different connection cannot safely continue that response chain. If an alias is
        // repointed between turns, V1 cannot detect the original provider connection.
        if has_previous_response && target.provider_id != primary_provider_id {
            continue;
        }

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
            // Budget validation only reads, while the rate-limit check counts this client request.
            limit_context = state
                .usage_limit_service()
                .validate_limits(client_id)
                .await?;
            state.rate_limit_service().check(client_id).await?;
            limits_validated = true;
        }

        // TODO(v2): Validate that the resolved model supports the Responses API. V1 routes by
        // model name without enforcing endpoint-specific model capabilities.
        request.model = target.provider_model;

        if streaming {
            match provider.response_stream(request).await {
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

        match provider.response(request).await {
            Ok(response) => {
                if let Some(limit_context) = limit_context.as_ref() {
                    let total_tokens = response
                        .total_tokens()
                        .ok_or(RequestLimitError::MissingUsage)?;
                    state
                        .usage_limit_service()
                        .update_usage(limit_context, total_tokens)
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

/// Converts native provider events into an SSE response and accounts for terminal usage.
fn streaming_response(
    state: AppState,
    provider: ProviderId,
    provider_stream: ResponseEventStream,
    limit_context: Option<RequestLimitContext>,
) -> Response {
    let client_stream = provider_stream.then(move |result| {
        let state = state.clone();
        let limit_context = limit_context.clone();
        async move {
            let event = match result {
                Ok(event) => {
                    if let Some(limit_context) = limit_context.as_ref()
                        && let Some(total_tokens) = event.total_tokens
                        && let Err(error) = state
                            .usage_limit_service()
                            .update_usage(limit_context, total_tokens)
                            .await
                    {
                        return Ok::<Event, Infallible>(response_stream_error_event(
                            error.to_string(),
                            None,
                        ));
                    }

                    match client_event(provider, event.event) {
                        Ok(event) => event,
                        Err(error) => response_stream_error_event(error.message, None),
                    }
                }
                Err(error) => response_stream_error_event(
                    error.message,
                    error.status.map(|status| status.to_string()),
                ),
            };

            Ok::<Event, Infallible>(event)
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

/// Builds the client SSE event from the provider's native Responses API JSON event.
fn client_event(provider: ProviderId, event: Value) -> Result<Event, ProviderError> {
    let event_type = event
        .get("type")
        .and_then(Value::as_str)
        .ok_or_else(|| {
            ProviderError::new(
                ProviderErrorKind::Unknown,
                provider,
                None,
                "Responses API stream event did not include a type",
            )
        })?
        .to_owned();
    let data = serde_json::to_string(&event).map_err(|error| {
        ProviderError::new(
            ProviderErrorKind::Unknown,
            provider,
            None,
            format!("failed to encode Responses API stream event: {error}"),
        )
    })?;

    Ok(Event::default().event(event_type).data(data))
}

/// Builds a Responses API-compatible SSE error event generated by the gateway.
fn response_stream_error_event(message: String, code: Option<String>) -> Event {
    Event::default().event("error").data(
        json!({
            "type": "error",
            "code": code,
            "message": message,
            "param": null,
        })
        .to_string(),
    )
}
