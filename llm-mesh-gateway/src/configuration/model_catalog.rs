use std::{collections::HashSet, sync::Arc};

use async_trait::async_trait;

use crate::providers::ProviderId;

use crate::services::{
    ModelCatalogSnapshotPublisher, RawModelCatalogSnapshot, build_model_catalog_snapshot,
};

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
    /// Providers this deployment has a usable adapter for. A record whose provider is
    /// absent from this set fails validation, so no snapshot is published for
    /// configuration the gateway could not serve.
    configured_providers: HashSet<ProviderId>,
}

impl ModelCatalogConfigurationLoader {
    pub fn new(
        source: Arc<dyn ModelCatalogSource>,
        publisher: Arc<dyn ModelCatalogSnapshotPublisher>,
        configured_providers: HashSet<ProviderId>,
    ) -> Self {
        Self {
            source,
            publisher,
            configured_providers,
        }
    }
}

#[async_trait]
impl ConfigurationLoader for ModelCatalogConfigurationLoader {
    fn name(&self) -> &'static str {
        "model_catalog"
    }

    async fn load(&self) -> Result<(), ConfigurationLoaderError> {
        let raw = self.source.load_catalog().await?;
        let snapshot = build_model_catalog_snapshot(raw, &self.configured_providers)?;
        self.publisher.publish(snapshot);
        Ok(())
    }
}
