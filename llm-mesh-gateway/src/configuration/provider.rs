use std::sync::Arc;

use async_trait::async_trait;
use serde_json::Value;
use uuid::Uuid;

use crate::stores::{ConfigurationStore, StoredProviderConfigurationRecord};

use super::ConfigurationSourceError;

/// Provider connection data loaded for a later runtime-construction step.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProviderConfigurationRecord {
    pub id: Uuid,
    pub name: String,
    pub provider_type: String,
    pub base_url: Option<String>,
    pub credential_reference: String,
    pub region: Option<String>,
    pub enabled: bool,
    pub timeout_ms: Option<i32>,
    pub max_retries: i32,
    pub settings: Value,
}

/// Reads provider connection data without deciding how it is used at runtime.
#[async_trait]
pub trait ProviderConfigurationSource: Send + Sync {
    async fn load_provider_configurations(
        &self,
    ) -> Result<Vec<ProviderConfigurationRecord>, ConfigurationSourceError>;
}

/// Loads provider connection data from its configured source.
pub struct ProviderConfigurationLoader {
    source: Arc<dyn ProviderConfigurationSource>,
}

struct StoreBackedProviderConfigurationSource {
    store: Arc<dyn ConfigurationStore>,
}

impl StoreBackedProviderConfigurationSource {
    fn new(store: Arc<dyn ConfigurationStore>) -> Self {
        Self { store }
    }
}

impl From<StoredProviderConfigurationRecord> for ProviderConfigurationRecord {
    fn from(record: StoredProviderConfigurationRecord) -> Self {
        Self {
            id: record.id,
            name: record.name,
            provider_type: record.provider_type,
            base_url: record.base_url,
            credential_reference: record.credential_reference,
            region: record.region,
            enabled: record.enabled,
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
    ) -> Result<Vec<ProviderConfigurationRecord>, ConfigurationSourceError> {
        Ok(self
            .store
            .load_provider_configurations()
            .await?
            .into_iter()
            .map(Into::into)
            .collect())
    }
}

impl ProviderConfigurationLoader {
    pub fn new(source: Arc<dyn ProviderConfigurationSource>) -> Self {
        Self { source }
    }

    /// Creates a provider configuration loader backed by durable configuration storage.
    pub fn from_store(store: Arc<dyn ConfigurationStore>) -> Self {
        Self::new(Arc::new(StoreBackedProviderConfigurationSource::new(store)))
    }

    /// Reads every provider record without publishing or constructing runtime adapters.
    pub async fn load(&self) -> Result<Vec<ProviderConfigurationRecord>, ConfigurationSourceError> {
        self.source.load_provider_configurations().await
    }
}

#[cfg(test)]
mod tests;
