use std::sync::Arc;

use arc_swap::ArcSwap;

use crate::services::authentication::{ClientIdentityProvider, ClientIdentitySnapshot};
use crate::services::model_catalog::{ModelCatalogProvider, ModelCatalogSnapshot};
use crate::services::routing::{ModelRoutingProvider, ModelRoutingSnapshot};

/// The complete set of managed configuration data-plane services read from.
///
/// Domains are individually `Arc`-wrapped so a narrow view over one domain
/// (see [`ClientIdentityView`], [`ModelRoutingView`], and [`ModelCatalogView`])
/// can hand out its `Arc` without cloning the domain's contents on every
/// request.
#[derive(Default)]
pub struct GatewaySnapshot {
    pub clients: Arc<ClientIdentitySnapshot>,
    pub routing: Arc<ModelRoutingSnapshot>,
    pub models: Arc<ModelCatalogSnapshot>,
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

/// Supplies the current immutable gateway snapshot to data-plane services.
pub trait GatewaySnapshotProvider: Send + Sync {
    fn current(&self) -> Arc<GatewaySnapshot>;
}

/// Holds the current immutable gateway snapshot in memory.
///
/// The configuration worker replaces this snapshot after loading and
/// validating managed configuration from PostgreSQL. Every domain is
/// replaced together so a request never observes clients and routing from
/// two different configuration versions.
pub struct InMemoryGatewaySnapshotProvider {
    current: ArcSwap<GatewaySnapshot>,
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

/// Projects a shared gateway snapshot's client domain as a `ClientIdentityProvider`.
pub struct ClientIdentityView {
    snapshot_provider: Arc<dyn GatewaySnapshotProvider>,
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

/// Projects a shared gateway snapshot's routing domain as a `ModelRoutingProvider`.
pub struct ModelRoutingView {
    snapshot_provider: Arc<dyn GatewaySnapshotProvider>,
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

/// Projects a shared gateway snapshot's model-catalog domain as a `ModelCatalogProvider`.
pub struct ModelCatalogView {
    snapshot_provider: Arc<dyn GatewaySnapshotProvider>,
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
