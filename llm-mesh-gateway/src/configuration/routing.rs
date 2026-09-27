use std::{collections::HashSet, sync::Arc};

use async_trait::async_trait;

use crate::providers::ProviderName;

use crate::services::{
    ModelRoutingSnapshotPublisher, RawModelRoutingSnapshot, build_model_routing_snapshot,
};

use super::{ConfigurationLoader, ConfigurationLoaderError, ConfigurationSourceError};

/// Loads the complete raw model-routing configuration from an external source.
#[async_trait]
pub trait ModelRoutingSource: Send + Sync {
    async fn load_routes(&self) -> Result<RawModelRoutingSnapshot, ConfigurationSourceError>;
}

/// Loads, validates, and publishes model-routing configuration.
pub struct ModelRoutingConfigurationLoader {
    source: Arc<dyn ModelRoutingSource>,
    publisher: Arc<dyn ModelRoutingSnapshotPublisher>,
    /// Providers this deployment can call; a record naming any other is rejected.
    configured_providers: HashSet<ProviderName>,
}

impl ModelRoutingConfigurationLoader {
    pub fn new(
        source: Arc<dyn ModelRoutingSource>,
        publisher: Arc<dyn ModelRoutingSnapshotPublisher>,
        configured_providers: HashSet<ProviderName>,
    ) -> Self {
        Self {
            source,
            publisher,
            configured_providers,
        }
    }
}

#[async_trait]
impl ConfigurationLoader for ModelRoutingConfigurationLoader {
    fn name(&self) -> &'static str {
        "routing"
    }

    async fn load(&self) -> Result<(), ConfigurationLoaderError> {
        let raw = self.source.load_routes().await?;
        let snapshot = build_model_routing_snapshot(raw, &self.configured_providers)?;
        self.publisher.publish(snapshot);
        Ok(())
    }
}
