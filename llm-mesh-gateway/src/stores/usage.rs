use std::error::Error;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Validated budget policy representation stored in the shared runtime store.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct RuntimeBudgetPolicy {
    pub policy_id: String,
    pub client_id: String,
    pub quota: u64,
    pub period_hours: u32,
}

/// Defines the persistence operations required by the usage service.
///
/// Domain-specific usage operations will be added as usage tracking is
/// implemented. Keeping this boundary independent of Redis allows another
/// storage implementation to be introduced without changing the service.

#[derive(Debug, Error)]
pub enum UsageStoreError {
    #[error("invalid data for usage store operation '{operation}': {message}")]
    InvalidData {
        operation: &'static str,
        message: String,
    },
    #[error("usage store authentication failed: {source}")]
    Authentication {
        #[source]
        source: Box<dyn Error + Send + Sync>,
    },
    #[error("usage store operation '{operation}' timed out: {source}")]
    Timeout {
        operation: &'static str,
        #[source]
        source: Box<dyn Error + Send + Sync>,
    },
    #[error("usage store resource failure during '{operation}': {source}")]
    Resource {
        operation: &'static str,
        #[source]
        source: Box<dyn Error + Send + Sync>,
    },
}

#[async_trait]
pub trait UsageStore: Send + Sync {
    async fn get_budget_policy(
        &self,
        client_id: &str,
    ) -> Result<Option<RuntimeBudgetPolicy>, UsageStoreError>;
    async fn get_usage(&self, key: &str) -> Result<u64, UsageStoreError>;
    async fn increment_usage(
        &self,
        key: &str,
        amount: u64,
        expires_at: u64,
    ) -> Result<u64, UsageStoreError>;
    async fn reset_usage(&self, key: &str) -> Result<(), UsageStoreError>;
    async fn set_usage(&self, key: &str, amount: u64) -> Result<(), UsageStoreError>;
    async fn delete_usage(&self, key: &str) -> Result<(), UsageStoreError>;

    /// Atomically replaces all active client budget-policy definitions.
    async fn replace_budget_policies(
        &self,
        policies: &[RuntimeBudgetPolicy],
    ) -> Result<(), UsageStoreError>;

    /// Confirms the store's backing dependency is reachable.
    async fn ping(&self) -> Result<(), UsageStoreError>;
}
