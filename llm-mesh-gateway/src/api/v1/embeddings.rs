use axum::{
    Extension, Json, Router,
    extract::{State, rejection::JsonRejection},
    response::{IntoResponse, Response},
    routing::post,
};

use crate::{
    app_state::AppState,
    services::{AuthenticatedClient, RoutedModel},
};

use super::models::{ApiError, EmbeddingRequest};

/// Builds the V1 embeddings route group.
pub(super) fn router() -> Router<AppState> {
    Router::new().route("/embeddings", post(create))
}

/// Handles a buffered embeddings request and records its token usage.
async fn create(
    State(state): State<AppState>,
    Extension(client): Extension<AuthenticatedClient>,
    payload: Result<Json<EmbeddingRequest>, JsonRejection>,
) -> Result<Response, ApiError> {
    let Json(mut request) = payload.map_err(|error| ApiError::InvalidJson(error.to_string()))?;
    request.validate().map_err(ApiError::InvalidRequest)?;

    let routed = state
        .policy_service()
        .route_model(&request.model, &request.model_fallbacks)
        .await?;
    execute_with_fallback(state, client.id, &mut request, routed).await
}

/// Tries the primary Embeddings target and each fallback in order.
async fn execute_with_fallback(
    state: AppState,
    client_id: uuid::Uuid,
    request: &mut EmbeddingRequest,
    routed: RoutedModel,
) -> Result<Response, ApiError> {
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
            // Budget validation only reads, while the rate-limit check counts this client request.
            limit_context = state
                .usage_limit_service()
                .validate_limits(client_id)
                .await?;
            state.rate_limit_service().check(client_id).await?;
            limits_validated = true;
        }

        // TODO(v2): Validate that the resolved model supports Embeddings. V1 routes by model name
        // without enforcing endpoint-specific model capabilities.
        request.model = target.provider_model;

        match provider.embedding(request).await {
            Ok(response) => {
                if let Some(limit_context) = limit_context.as_ref() {
                    state
                        .usage_limit_service()
                        .update_usage(limit_context, response.total_tokens())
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
