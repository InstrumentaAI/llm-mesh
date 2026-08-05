mod chat;
mod completions;
mod embeddings;
mod models;

use axum::Router;

use crate::app_state::AppState;

/// Combines all V1 data-plane endpoint groups.
pub fn router() -> Router<AppState> {
    Router::new()
        .merge(chat::router())
        .merge(completions::router())
        .merge(embeddings::router())
        .merge(models::router())
}
