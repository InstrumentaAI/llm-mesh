use std::{collections::HashMap, sync::Arc};

use async_trait::async_trait;
use thiserror::Error;
use uuid::Uuid;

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

#[derive(Debug, Error)]
#[error("model {model_id} references missing provider {provider_id}")]
struct MissingModelProvider {
    model_id: Uuid,
    provider_id: Uuid,
}

impl StoreBackedModelCatalogSource {
    fn new(store: Arc<dyn ConfigurationStore>) -> Self {
        Self { store }
    }
}

#[async_trait]
impl ModelCatalogSource for StoreBackedModelCatalogSource {
    async fn load_catalog(&self) -> Result<RawModelCatalogSnapshot, ConfigurationSourceError> {
        let configuration = self.store.load_model_configuration().await?;
        let providers = configuration
            .providers
            .into_iter()
            .map(|provider| (provider.id, provider))
            .collect::<HashMap<_, _>>();
        let mut models = Vec::new();

        for model in configuration.models {
            let provider = providers.get(&model.provider_id).ok_or_else(|| {
                ConfigurationSourceError::invalid_data(MissingModelProvider {
                    model_id: model.id,
                    provider_id: model.provider_id,
                })
            })?;

            if !model.enabled || !provider.enabled {
                continue;
            }

            models.push(RawModelCatalogRecord {
                model: model.name.clone(),
                provider: provider.provider_type.clone(),
                provider_model: model.name,
            });
        }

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
