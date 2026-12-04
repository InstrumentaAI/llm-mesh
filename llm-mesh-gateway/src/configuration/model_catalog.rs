use std::sync::Arc;

use async_trait::async_trait;

use crate::services::{
    ModelCatalogSnapshotPublisher, RawModelCatalogRecord, RawModelCatalogSnapshot,
    build_model_catalog_snapshot,
};
use crate::stores::ConfigurationStore;

use super::{ConfigurationLoader, ConfigurationLoaderError, ConfigurationSourceError};

/// Loads the complete raw model catalog from an external source.
#[async_trait]
pub trait ModelCatalogSource: Send + Sync {
    async fn load_catalog(&self) -> Result<RawModelCatalogSnapshot, ConfigurationSourceError>;
}

/// Loads, validates, and publishes model-catalog configuration.
pub struct ModelCatalogConfigurationLoader {
    source: Arc<dyn ModelCatalogSource>,
    publisher: Arc<dyn ModelCatalogSnapshotPublisher>,
}

struct StoreBackedModelCatalogSource {
    store: Arc<dyn ConfigurationStore>,
}

impl StoreBackedModelCatalogSource {
    fn new(store: Arc<dyn ConfigurationStore>) -> Self {
        Self { store }
    }
}

#[async_trait]
impl ModelCatalogSource for StoreBackedModelCatalogSource {
    async fn load_catalog(&self) -> Result<RawModelCatalogSnapshot, ConfigurationSourceError> {
        let models = self
            .store
            .load_model_catalog()
            .await?
            .into_iter()
            .map(|record| {
                let catalog_name = format!("{}/{}", record.provider_name, record.model_name);
                RawModelCatalogRecord {
                    model_id: record.model_id,
                    catalog_name,
                    provider_id: record.provider_id,
                    provider: record.provider_type,
                    provider_model: record.model_name,
                    created_at: record.created_at,
                }
            })
            .collect();

        Ok(RawModelCatalogSnapshot { models })
    }
}

impl ModelCatalogConfigurationLoader {
    pub fn new(
        source: Arc<dyn ModelCatalogSource>,
        publisher: Arc<dyn ModelCatalogSnapshotPublisher>,
    ) -> Self {
        Self { source, publisher }
    }

    /// Creates a model-catalog loader backed by durable configuration storage.
    pub fn from_store(
        store: Arc<dyn ConfigurationStore>,
        publisher: Arc<dyn ModelCatalogSnapshotPublisher>,
    ) -> Self {
        Self::new(
            Arc::new(StoreBackedModelCatalogSource::new(store)),
            publisher,
        )
    }
}

#[async_trait]
impl ConfigurationLoader for ModelCatalogConfigurationLoader {
    fn name(&self) -> &'static str {
        "model_catalog"
    }

    async fn load(&self) -> Result<(), ConfigurationLoaderError> {
        let raw = self.source.load_catalog().await?;
        let snapshot = build_model_catalog_snapshot(raw)?;
        self.publisher.publish(snapshot);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
