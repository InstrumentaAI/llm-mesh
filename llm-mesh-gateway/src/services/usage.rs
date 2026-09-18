use std::sync::Arc;

use async_trait::async_trait;
use thiserror::Error;

use crate::api::v1::models::{ChatCompletionRequest, ChatCompletionResponse};
use crate::stores::UsageStore;

/// Failures produced while tracking request usage.
#[derive(Debug, Error)]
pub enum UsageError {
    #[error("usage tracking failed: {0}")]
    Tracking(String),
    #[error("usage store is unavailable: {0}")]
    Unavailable(String),
}

/// Defines how the gateway accounts for and limits caller usage.
///
/// A later implementation will use Redis for low-latency limits and PostgreSQL
/// for durable usage and cost records.
#[async_trait]
pub trait UsageService: Send + Sync {
    async fn track_chat_completion(
        &self,
        request: &ChatCompletionRequest,
        response: &ChatCompletionResponse,
    ) -> Result<(), UsageError>;

    /// Confirms the usage store dependency is reachable.
    async fn check_readiness(&self) -> Result<(), UsageError>;
}

/// Coordinates usage accounting independently of its storage implementation.
pub struct DefaultUsageService {
    store: Arc<dyn UsageStore>,
}

impl DefaultUsageService {
    /// Creates a usage service backed by the provided usage store.
    pub fn new(store: Arc<dyn UsageStore>) -> Self {
        Self { store }
    }
}

#[async_trait]
impl UsageService for DefaultUsageService {
    async fn track_chat_completion(
        &self,
        _request: &ChatCompletionRequest,
        _response: &ChatCompletionResponse,
    ) -> Result<(), UsageError> {
        // Persistence is introduced after the usage-record contract is defined.
        let _ = &self.store;
        Ok(())
    }

    async fn check_readiness(&self) -> Result<(), UsageError> {
        self.store
            .ping()
            .await
            .map_err(|error| UsageError::Unavailable(error.to_string()))
    }
}

/// Creates a usage service backed by the provided usage store.
pub fn default_usage_service(store: Arc<dyn UsageStore>) -> Arc<dyn UsageService> {
    Arc::new(DefaultUsageService::new(store))
}
