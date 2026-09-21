use std::sync::Arc;

use arc_swap::ArcSwap;

use super::ds::{
    ClientIdentityView, GatewaySnapshot, InMemoryGatewaySnapshotProvider, ModelCatalogView,
    ModelRoutingView,
};
use crate::services::authentication::{ClientIdentityProvider, ClientIdentitySnapshot};
use crate::services::model_catalog::{ModelCatalogProvider, ModelCatalogSnapshot};
use crate::services::routing::{ModelRoutingProvider, ModelRoutingSnapshot};

/// Supplies the current immutable gateway snapshot to data-plane services.
pub trait GatewaySnapshotProvider: Send + Sync {
    fn current(&self) -> Arc<GatewaySnapshot>;
}

impl GatewaySnapshot {
    /// Creates a snapshot from its component domains.
    pub fn new(
        clients: ClientIdentitySnapshot,
        routing: ModelRoutingSnapshot,
        models: ModelCatalogSnapshot,
    ) -> Self {
        Self {
            clients: Arc::new(clients),
            routing: Arc::new(routing),
            models: Arc::new(models),
        }
    }
}

impl InMemoryGatewaySnapshotProvider {
    pub fn new(snapshot: GatewaySnapshot) -> Self {
        Self {
            current: ArcSwap::from_pointee(snapshot),
        }
    }

    /// Replaces the active snapshot while in-flight requests retain the old one.
    pub fn replace(&self, snapshot: GatewaySnapshot) {
        self.current.store(Arc::new(snapshot));
    }
}

impl GatewaySnapshotProvider for InMemoryGatewaySnapshotProvider {
    fn current(&self) -> Arc<GatewaySnapshot> {
        self.current.load_full()
    }
}

impl ClientIdentityView {
    pub fn new(snapshot_provider: Arc<dyn GatewaySnapshotProvider>) -> Self {
        Self { snapshot_provider }
    }
}

impl ClientIdentityProvider for ClientIdentityView {
    fn current_identities(&self) -> Arc<ClientIdentitySnapshot> {
        self.snapshot_provider.current().clients.clone()
    }
}

impl ModelRoutingView {
    pub fn new(snapshot_provider: Arc<dyn GatewaySnapshotProvider>) -> Self {
        Self { snapshot_provider }
    }
}

impl ModelRoutingProvider for ModelRoutingView {
    fn current_routes(&self) -> Arc<ModelRoutingSnapshot> {
        self.snapshot_provider.current().routing.clone()
    }
}

impl ModelCatalogView {
    pub fn new(snapshot_provider: Arc<dyn GatewaySnapshotProvider>) -> Self {
        Self { snapshot_provider }
    }
}

impl ModelCatalogProvider for ModelCatalogView {
    fn current_models(&self) -> Arc<ModelCatalogSnapshot> {
        self.snapshot_provider.current().models.clone()
    }
}
