use std::sync::Arc;

use async_trait::async_trait;

use crate::services::{
    ProviderConfigurationSnapshotPublisher, RawProviderConfigurationRecord,
    RawProviderConfigurationSnapshot, build_provider_configuration_snapshot,
};
use crate::stores::{ConfigurationStore, StoredProviderConfigurationRecord};

use super::{ConfigurationLoader, ConfigurationLoaderError, ConfigurationSourceError};

/// Loads complete raw provider connection configuration from an external source.
#[async_trait]
pub trait ProviderConfigurationSource: Send + Sync {
    async fn load_provider_configurations(
        &self,
    ) -> Result<RawProviderConfigurationSnapshot, ConfigurationSourceError>;
}

/// Loads, validates, and publishes provider connection configuration.
pub struct ProviderConfigurationLoader {
    source: Arc<dyn ProviderConfigurationSource>,
    publisher: Arc<dyn ProviderConfigurationSnapshotPublisher>,
}

struct StoreBackedProviderConfigurationSource {
    store: Arc<dyn ConfigurationStore>,
}

impl StoreBackedProviderConfigurationSource {
    fn new(store: Arc<dyn ConfigurationStore>) -> Self {
        Self { store }
    }
}

impl From<StoredProviderConfigurationRecord> for RawProviderConfigurationRecord {
    fn from(record: StoredProviderConfigurationRecord) -> Self {
        Self {
            id: record.id,
            name: record.name,
            provider_type: record.provider_type,
            base_url: record.base_url,
            credential_reference: record.credential_reference,
            region: record.region,
            timeout_ms: record.timeout_ms,
            max_retries: record.max_retries,
            settings: record.settings,
        }
    }
}

#[async_trait]
impl ProviderConfigurationSource for StoreBackedProviderConfigurationSource {
    async fn load_provider_configurations(
        &self,
    ) -> Result<RawProviderConfigurationSnapshot, ConfigurationSourceError> {
        let providers = self.store.load_provider_configurations().await?;
        Ok(RawProviderConfigurationSnapshot {
            providers: providers.into_iter().map(Into::into).collect(),
        })
    }
}

impl ProviderConfigurationLoader {
    pub fn new(
        source: Arc<dyn ProviderConfigurationSource>,
        publisher: Arc<dyn ProviderConfigurationSnapshotPublisher>,
    ) -> Self {
        Self { source, publisher }
    }

    /// Creates a provider configuration loader backed by durable configuration storage.
    pub fn from_store(
        store: Arc<dyn ConfigurationStore>,
        publisher: Arc<dyn ProviderConfigurationSnapshotPublisher>,
    ) -> Self {
        Self::new(
            Arc::new(StoreBackedProviderConfigurationSource::new(store)),
            publisher,
        )
    }
}

#[async_trait]
impl ConfigurationLoader for ProviderConfigurationLoader {
    fn name(&self) -> &'static str {
        "provider_configurations"
    }

    async fn load(&self) -> Result<(), ConfigurationLoaderError> {
        let raw = self.source.load_provider_configurations().await?;
        let snapshot = build_provider_configuration_snapshot(raw)?;
        self.publisher.publish(snapshot);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
