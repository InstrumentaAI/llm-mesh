use axum::{Json, Router, extract::State, routing::get};

use crate::app_state::AppState;

use super::models::{ModelListResponse, ModelObject};

/// Builds the V1 model-discovery route group.
pub(super) fn router() -> Router<AppState> {
    Router::new().route("/models", get(list))
}

/// Lists the enabled models in the current in-memory catalog snapshot.
async fn list(State(state): State<AppState>) -> Json<ModelListResponse> {
    let mut models = state.policy_service().list_models();
    models.sort_unstable_by(|left, right| left.id.cmp(&right.id));

    Json(ModelListResponse {
        object: "list".to_owned(),
        data: models
            .into_iter()
            .map(|model| ModelObject {
                id: model.id,
                object: "model".to_owned(),
                created: model.created_at,
                owned_by: model.provider.to_string(),
                shutdown_date: None,
            })
            .collect(),
    })
}
