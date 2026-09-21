use std::sync::Arc;

use arc_swap::ArcSwap;

use super::utils::GatewaySnapshotProvider;
use crate::services::authentication::ClientIdentitySnapshot;
use crate::services::model_catalog::ModelCatalogSnapshot;
use crate::services::routing::ModelRoutingSnapshot;

/**
The complete set of managed configuration data-plane services read from.

Domains (clients, routing, models) are individually `Arc`-wrapped so a narrow view over one
domain (see [`super::utils::ClientIdentityView`], [`super::utils::ModelRoutingView`], and
[`super::utils::ModelCatalogView`]) can hand out its `Arc` without cloning the domain's contents
on every request.

```text
GatewaySnapshot {
    clients: Arc(ClientIdentitySnapshot),
    routing: Arc(ModelRoutingSnapshot),
    models: Arc(ModelCatalogSnapshot),
}
```
*/
#[derive(Default)]
pub struct GatewaySnapshot {
    pub clients: Arc<ClientIdentitySnapshot>,
    pub routing: Arc<ModelRoutingSnapshot>,
    pub models: Arc<ModelCatalogSnapshot>,
}

/**
Holds the current immutable gateway snapshot in memory.

The configuration worker replaces this snapshot after loading and validating managed
configuration from PostgreSQL. Every domain is replaced together so a request never observes
clients and routing from two different configuration versions.

```text
InMemoryGatewaySnapshotProvider {
    current: ArcSwap(GatewaySnapshot N),
}
```
*/
pub struct InMemoryGatewaySnapshotProvider {
    pub(super) current: ArcSwap<GatewaySnapshot>,
}

/// Projects a shared gateway snapshot's client domain as a `ClientIdentityProvider`.
pub struct ClientIdentityView {
    pub(super) snapshot_provider: Arc<dyn GatewaySnapshotProvider>,
}

/// Projects a shared gateway snapshot's routing domain as a `ModelRoutingProvider`.
pub struct ModelRoutingView {
    pub(super) snapshot_provider: Arc<dyn GatewaySnapshotProvider>,
}

/// Projects a shared gateway snapshot's model-catalog domain as a `ModelCatalogProvider`.
pub struct ModelCatalogView {
    pub(super) snapshot_provider: Arc<dyn GatewaySnapshotProvider>,
}
