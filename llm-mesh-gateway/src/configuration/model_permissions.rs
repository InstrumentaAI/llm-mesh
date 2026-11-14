use std::sync::Arc;

use async_trait::async_trait;

use crate::services::{
    ModelPermissionSnapshotPublisher, RawModelPermissionRecord, RawModelPermissionSnapshot,
    build_model_permission_snapshot,
};
use crate::stores::{ConfigurationStore, StoredModelPermissionRecord};

use super::{ConfigurationLoader, ConfigurationLoaderError, ConfigurationSourceError};

/// Loads the complete raw client-to-model permission configuration.
#[async_trait]
pub trait ModelPermissionSource: Send + Sync {
    async fn load_permissions(
        &self,
    ) -> Result<RawModelPermissionSnapshot, ConfigurationSourceError>;
}

/// Loads, validates, and publishes client-to-model permissions.
pub struct ModelPermissionConfigurationLoader {
    source: Arc<dyn ModelPermissionSource>,
    publisher: Arc<dyn ModelPermissionSnapshotPublisher>,
}

struct StoreBackedModelPermissionSource {
    store: Arc<dyn ConfigurationStore>,
}

impl StoreBackedModelPermissionSource {
    fn new(store: Arc<dyn ConfigurationStore>) -> Self {
        Self { store }
    }
}

impl From<StoredModelPermissionRecord> for RawModelPermissionRecord {
    fn from(record: StoredModelPermissionRecord) -> Self {
        Self {
            client_id: record.client_id,
            model_id: record.model_id,
            effect: record.effect,
        }
    }
}

#[async_trait]
impl ModelPermissionSource for StoreBackedModelPermissionSource {
    async fn load_permissions(
        &self,
    ) -> Result<RawModelPermissionSnapshot, ConfigurationSourceError> {
        let permissions = self.store.load_model_permissions().await?;
        Ok(RawModelPermissionSnapshot {
            permissions: permissions.into_iter().map(Into::into).collect(),
        })
    }
}

impl ModelPermissionConfigurationLoader {
    pub fn new(
        source: Arc<dyn ModelPermissionSource>,
        publisher: Arc<dyn ModelPermissionSnapshotPublisher>,
    ) -> Self {
        Self { source, publisher }
    }

    /// Creates a permission loader backed by durable configuration storage.
    pub fn from_store(
        store: Arc<dyn ConfigurationStore>,
        publisher: Arc<dyn ModelPermissionSnapshotPublisher>,
    ) -> Self {
        Self::new(
            Arc::new(StoreBackedModelPermissionSource::new(store)),
            publisher,
        )
    }
}

#[async_trait]
impl ConfigurationLoader for ModelPermissionConfigurationLoader {
    fn name(&self) -> &'static str {
        "model_permissions"
    }

    async fn load(&self) -> Result<(), ConfigurationLoaderError> {
        let raw = self.source.load_permissions().await?;
        let snapshot = build_model_permission_snapshot(raw)?;
        self.publisher.publish(snapshot);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
