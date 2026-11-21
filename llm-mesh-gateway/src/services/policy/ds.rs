use std::sync::Arc;

use thiserror::Error;
use uuid::Uuid;

use crate::providers::ProviderId;
use crate::services::model_catalog::ModelCatalogProvider;
use crate::services::routing::{ModelRoutingProvider, RouteTarget};

/// A requested model resolved to its concrete provider target.
#[derive(Debug)]
pub struct RoutedModel {
    pub provider_id: Uuid,
    pub provider: ProviderId,
    pub provider_model: String,
    /// Fallback targets resolved in order; not yet executed on failure. See
    /// `ModelRoutingPolicyService::route_model` for what "not yet executed" means.
    pub model_fallbacks: Vec<RouteTarget>,
}

/// Model metadata exposed through the public model-discovery endpoint.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AvailableModel {
    pub id: String,
    pub provider: ProviderId,
    pub created_at: i64,
}

/// Failures produced while evaluating request and routing policy.
#[derive(Debug, Error)]
pub enum PolicyError {
    #[error("request policy rejected the request: {0}")]
    Rejected(String),
}

/**
Resolves a request's `model` and `model_fallbacks` names against the current model-routing and
model-catalog snapshots, per the model-routing-and-aliasing RFC.

```text
ModelRoutingPolicyService {
    routing_provider: Arc(dyn ModelRoutingProvider),
    catalog_provider: Arc(dyn ModelCatalogProvider),
}
```
*/
pub struct ModelRoutingPolicyService {
    pub(super) routing_provider: Arc<dyn ModelRoutingProvider>,
    pub(super) catalog_provider: Arc<dyn ModelCatalogProvider>,
}
