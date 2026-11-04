use std::sync::Arc;

use async_trait::async_trait;

use crate::services::{
    RateLimitPolicySnapshotPublisher, RawRateLimitPolicyRecord, RawRateLimitPolicySnapshot,
    build_rate_limit_policy_snapshot,
};
use crate::stores::ConfigurationStore;

use super::{ConfigurationLoader, ConfigurationLoaderError, ConfigurationSourceError};

/// Loads the complete raw rate-limit policy configuration from an external source.
#[async_trait]
pub trait RateLimitPolicySource: Send + Sync {
    async fn load_policies(&self) -> Result<RawRateLimitPolicySnapshot, ConfigurationSourceError>;
}

/// Loads, validates, and publishes rate-limit policy configuration.
pub struct RateLimitPolicyConfigurationLoader {
    source: Arc<dyn RateLimitPolicySource>,
    publisher: Arc<dyn RateLimitPolicySnapshotPublisher>,
}

struct StoreBackedRateLimitPolicySource {
    store: Arc<dyn ConfigurationStore>,
}

impl StoreBackedRateLimitPolicySource {
    fn new(store: Arc<dyn ConfigurationStore>) -> Self {
        Self { store }
    }
}

#[async_trait]
impl RateLimitPolicySource for StoreBackedRateLimitPolicySource {
    async fn load_policies(&self) -> Result<RawRateLimitPolicySnapshot, ConfigurationSourceError> {
        let policies = self
            .store
            .load_rate_limit_policies()
            .await?
            .into_iter()
            .map(|record| RawRateLimitPolicyRecord {
                id: record.id,
                client_id: record.client_id,
                limit_value: record.limit_value,
                window_seconds: record.window_seconds,
            })
            .collect();

        Ok(RawRateLimitPolicySnapshot { policies })
    }
}

impl RateLimitPolicyConfigurationLoader {
    pub fn new(
        source: Arc<dyn RateLimitPolicySource>,
        publisher: Arc<dyn RateLimitPolicySnapshotPublisher>,
    ) -> Self {
        Self { source, publisher }
    }

    /// Creates a rate-limit policy loader backed by durable configuration storage.
    pub fn from_store(
        store: Arc<dyn ConfigurationStore>,
        publisher: Arc<dyn RateLimitPolicySnapshotPublisher>,
    ) -> Self {
        Self::new(
            Arc::new(StoreBackedRateLimitPolicySource::new(store)),
            publisher,
        )
    }
}

#[async_trait]
impl ConfigurationLoader for RateLimitPolicyConfigurationLoader {
    fn name(&self) -> &'static str {
        "rate_limit_policies"
    }

    async fn load(&self) -> Result<(), ConfigurationLoaderError> {
        let raw = self.source.load_policies().await?;
        let snapshot = build_rate_limit_policy_snapshot(raw)?;
        self.publisher.publish(snapshot);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
