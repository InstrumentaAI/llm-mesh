use axum::Router;

use super::{
    chat::router as chat_router,
    completions::router as completions_router,
    embeddings::router as embeddings_router,
    models::router as models_router,
};
use crate::app_state::AppState;

/// Combines all V1 data-plane endpoint groups.
pub fn router() -> Router<AppState> {
    return Router::new()
        .merge(chat_router())
        .merge(completions_router())
        .merge(embeddings_router())
        .merge(models_router());
}
