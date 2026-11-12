use axum::Router;

use super::{
    chat::router as chat_router, decision::router as decision_router,
    embeddings::router as embeddings_router, model_catalog::router as models_router,
    response::router as response_router,
    model_catalog::router as models_router, response::router as response_router,
};
use crate::app_state::AppState;

/// Combines all V1 data-plane endpoint groups.
pub fn router() -> Router<AppState> {
    Router::new()
        .merge(chat_router())
        .merge(decision_router())
        .merge(embeddings_router())
        .merge(models_router())
        .merge(response_router())
}
