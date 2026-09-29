use std::{collections::HashSet, sync::Arc};

use async_trait::async_trait;

use crate::providers::ProviderId;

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
    /// Providers this deployment has a usable adapter for. A record whose provider is
    /// absent from this set fails validation, so no snapshot is published for
    /// configuration the gateway could not serve.
    configured_providers: HashSet<ProviderId>,
}

impl ModelRoutingConfigurationLoader {
    pub fn new(
        source: Arc<dyn ModelRoutingSource>,
        publisher: Arc<dyn ModelRoutingSnapshotPublisher>,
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
