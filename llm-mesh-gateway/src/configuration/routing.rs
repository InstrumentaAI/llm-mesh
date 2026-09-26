use std::sync::Arc;

use async_trait::async_trait;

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
}

impl ModelRoutingConfigurationLoader {
    pub fn new(
        source: Arc<dyn ModelRoutingSource>,
        publisher: Arc<dyn ModelRoutingSnapshotPublisher>,
    ) -> Self {
        Self { source, publisher }
    }
}

#[async_trait]
impl ConfigurationLoader for ModelRoutingConfigurationLoader {
    fn name(&self) -> &'static str {
        "routing"
    }

    async fn load(&self) -> Result<(), ConfigurationLoaderError> {
        let raw = self.source.load_routes().await?;
        let snapshot = build_model_routing_snapshot(raw)?;
        self.publisher.publish(snapshot);
        Ok(())
    }
}
