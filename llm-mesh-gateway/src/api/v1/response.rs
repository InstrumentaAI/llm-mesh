use axum::{
    Extension, Json, Router,
    extract::{State, rejection::JsonRejection},
    response::{IntoResponse, Response},
    routing::post,
};

use crate::{
    app_state::AppState,
    services::{AuthenticatedClient, UsageError},
};

use super::models::{ApiError, ResponseRequest};

/// Builds the V1 Responses API route group.
pub(super) fn router() -> Router<AppState> {
    Router::new().route("/responses", post(create))
}

/// Handles a buffered Responses API request.
async fn create(
    State(state): State<AppState>,
    Extension(client): Extension<AuthenticatedClient>,
    payload: Result<Json<ResponseRequest>, JsonRejection>,
) -> Result<Response, ApiError> {
    let Json(mut request) = payload.map_err(|error| ApiError::InvalidJson(error.to_string()))?;
    request.validate().map_err(ApiError::InvalidRequest)?;

    if request.stream.unwrap_or(false) {
        return Err(ApiError::InvalidRequest(
            "Responses API streaming is not supported yet".to_owned(),
        ));
    }

    let routed = state
        .policy_service()
        .route_model(&request.model, &request.model_fallbacks)
        .await?;
    request.model = routed.provider_model;

    let provider = state
        .provider(routed.provider)
        .ok_or(ApiError::ProviderNotConfigured(routed.provider))?;

    let quota = state.usage_service().validate_quota(client.id).await?;
    let response = provider.response(&request).await?;

    if let Some(quota) = quota {
        let total_tokens = response.total_tokens().ok_or(UsageError::MissingUsage)?;
        state
            .usage_service()
            .update_quota(&quota, total_tokens)
            .await?;
    }

    Ok(Json(response).into_response())
}
