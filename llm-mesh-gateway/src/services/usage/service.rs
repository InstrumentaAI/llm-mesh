use std::sync::Arc;

use async_trait::async_trait;

use super::ds::{DefaultUsageService, UsageError};
use super::utils::UsageService;
use crate::api::v1::models::{ChatCompletionRequest, ChatCompletionResponse};
use crate::stores::UsageStore;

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
