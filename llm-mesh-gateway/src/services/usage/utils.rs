use async_trait::async_trait;

use super::ds::UsageError;
use crate::api::v1::models::{ChatCompletionRequest, ChatCompletionResponse};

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
