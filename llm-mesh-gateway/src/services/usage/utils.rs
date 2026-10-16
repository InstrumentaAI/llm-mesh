use async_trait::async_trait;
use uuid::Uuid;

use super::ds::{QuotaContext, UsageError};

/// Defines how the gateway accounts for and limits caller usage.
///
/// A later implementation will use Redis for low-latency limits and PostgreSQL
/// for durable usage and cost records.
#[async_trait]
pub trait UsageService: Send + Sync {
    /// Validates current consumption before a provider call.
    async fn validate_quota(&self, client_id: Uuid) -> Result<Option<QuotaContext>, UsageError>;

    /// Adds actual provider usage to the current quota window.
    async fn update_quota(&self, context: &QuotaContext, tokens: u64) -> Result<(), UsageError>;

    /// Confirms the usage store dependency is reachable.
    async fn check_readiness(&self) -> Result<(), UsageError>;
}
