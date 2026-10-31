use async_trait::async_trait;
use uuid::Uuid;

use super::ds::{RequestLimitContext, RequestLimitError};

/// Defines how the gateway admits requests and records their resulting usage.
#[async_trait]
pub trait RequestLimitService: Send + Sync {
    /// Validates every implemented request limit before a provider call.
    async fn validate_limits(
        &self,
        client_id: Uuid,
    ) -> Result<Option<RequestLimitContext>, RequestLimitError>;

    /// Placeholder for the future atomic Redis rate-limit check.
    async fn validate_rate_limit(&self, _client_id: Uuid) -> Result<(), RequestLimitError> {
        // TODO: Validate RPS together with quota in one atomic Redis operation.
        Err(RequestLimitError::RateLimitingNotImplemented)
    }

    /// Adds actual provider usage to the current quota window.
    async fn update_usage(
        &self,
        context: &RequestLimitContext,
        tokens: u64,
    ) -> Result<(), RequestLimitError>;

    /// Confirms the usage store dependency is reachable.
    async fn check_readiness(&self) -> Result<(), RequestLimitError>;
}
