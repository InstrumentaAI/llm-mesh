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
    services::{AuthenticatedClient, RequestLimitContext, RequestLimitError},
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
    let requested_model = request.model.clone();

    let routed = state
        .policy_service()
        .route_model(&request.model, &request.model_fallbacks)
        .await?;
    // TODO(v2): Validate that the resolved model supports the Responses API. V1 routes by model
    // name without enforcing endpoint-specific model capabilities.
    request.model = routed.provider_model;

    let provider = state
        .provider(routed.provider_id)
        .ok_or(ApiError::ProviderNotConfigured(routed.provider))?;

    // Budget first: it only reads. The rate check counts the request, and a request the budget
    // rejects must not count (rate-limiting RFC §2.2).
    let limit_context = state
        .usage_limit_service()
        .validate_limits(client.id)
        .await?;
    state.rate_limit_service().check(client.id).await?;
    if request.stream.unwrap_or(false) {
        let provider_stream = provider.response_stream(&request).await?;
        return Ok(streaming_response(
            state,
            routed.provider,
            provider_stream,
            requested_model,
            limit_context,
        ));
    }

    let mut response = provider.response(&request).await?;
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

/// Converts native provider events into an SSE response and accounts for terminal usage.
fn streaming_response(
    state: AppState,
    provider: ProviderId,
    provider_stream: ResponseEventStream,
    requested_model: String,
    limit_context: Option<RequestLimitContext>,
) -> Response {
    let client_stream = provider_stream.then(move |result| {
        let state = state.clone();
        let requested_model = requested_model.clone();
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

                    match client_event(provider, event.event, &requested_model) {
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
fn client_event(
    provider: ProviderId,
    mut event: Value,
    requested_model: &str,
) -> Result<Event, ProviderError> {
    if let Some(model) = event.pointer_mut("/response/model") {
        *model = Value::String(requested_model.to_owned());
    }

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
