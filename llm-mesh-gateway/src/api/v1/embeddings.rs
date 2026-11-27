use axum::{
    Extension, Json, Router,
    extract::{State, rejection::JsonRejection},
    response::{IntoResponse, Response},
    routing::post,
};

use crate::{app_state::AppState, services::AuthenticatedClient};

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
    let requested_model = request.model.clone();

    let routed = state
        .policy_service()
        .route_model(&request.model, &request.model_fallbacks)
        .await?;
    // TODO(v2): Validate that the resolved model supports Embeddings. V1 routes by model name
    // without enforcing endpoint-specific model capabilities.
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
    let mut response = provider.embedding(&request).await?;
    response.model = requested_model;

    if let Some(limit_context) = limit_context {
        state
            .usage_limit_service()
            .update_usage(&limit_context, response.total_tokens())
            .await?;
    }

    Ok(Json(response).into_response())
}
