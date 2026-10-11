use std::sync::Arc;

use async_trait::async_trait;

use crate::services::{
    BudgetPolicySnapshotPublisher, RawBudgetPolicyRecord, RawBudgetPolicySnapshot,
    build_budget_policy_snapshot,
};
use crate::stores::{ConfigurationStore, StoredBudgetPolicyRecord};

use super::{ConfigurationLoader, ConfigurationLoaderError, ConfigurationSourceError};

/// Loads the complete raw budget-policy configuration from an external source.
#[async_trait]
pub trait BudgetPolicySource: Send + Sync {
    async fn load_budget_policies(
        &self,
    ) -> Result<RawBudgetPolicySnapshot, ConfigurationSourceError>;
}

/// Loads, validates, and publishes budget-policy configuration.
pub struct BudgetPolicyConfigurationLoader {
    source: Arc<dyn BudgetPolicySource>,
    publisher: Arc<dyn BudgetPolicySnapshotPublisher>,
}

struct StoreBackedBudgetPolicySource {
    store: Arc<dyn ConfigurationStore>,
}

impl StoreBackedBudgetPolicySource {
    fn new(store: Arc<dyn ConfigurationStore>) -> Self {
        Self { store }
    }
}

impl From<StoredBudgetPolicyRecord> for RawBudgetPolicyRecord {
    fn from(record: StoredBudgetPolicyRecord) -> Self {
        Self {
            id: record.id,
            client_id: record.client_id,
            limit_amount: record.limit_amount,
            period: record.period,
            timezone: record.timezone,
            enabled: record.enabled,
        }
    }
}

#[async_trait]
impl BudgetPolicySource for StoreBackedBudgetPolicySource {
    async fn load_budget_policies(
        &self,
    ) -> Result<RawBudgetPolicySnapshot, ConfigurationSourceError> {
        let policies = self.store.load_budget_policies().await?;
        Ok(RawBudgetPolicySnapshot {
            policies: policies.into_iter().map(Into::into).collect(),
        })
    }
}

impl BudgetPolicyConfigurationLoader {
    pub fn new(
        source: Arc<dyn BudgetPolicySource>,
        publisher: Arc<dyn BudgetPolicySnapshotPublisher>,
    ) -> Self {
        Self { source, publisher }
    }

    /// Creates a budget-policy loader backed by durable configuration storage.
    pub fn from_store(
        store: Arc<dyn ConfigurationStore>,
        publisher: Arc<dyn BudgetPolicySnapshotPublisher>,
    ) -> Self {
        Self::new(
            Arc::new(StoreBackedBudgetPolicySource::new(store)),
            publisher,
        )
    }
}

#[async_trait]
impl ConfigurationLoader for BudgetPolicyConfigurationLoader {
    fn name(&self) -> &'static str {
        "budget_policies"
    }

    async fn load(&self) -> Result<(), ConfigurationLoaderError> {
        let raw = self.source.load_budget_policies().await?;
        let snapshot = build_budget_policy_snapshot(raw)?;
        self.publisher.publish(snapshot).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
