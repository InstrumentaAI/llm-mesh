use std::sync::Arc;

use thiserror::Error;

use crate::api::v1::models::ChatCompletionRequest;
use crate::providers::ProviderName;
use crate::services::model_catalog::ModelCatalogProvider;
use crate::services::routing::{ModelRoutingProvider, RouteTarget};

/// A chat-completion request with its selected provider target.
#[derive(Debug)]
pub struct RoutedChatCompletionRequest {
    pub provider: ProviderName,
    pub request: ChatCompletionRequest,
    /// Fallback targets resolved in order; not yet executed on failure. See
    /// `ModelRoutingPolicyService::route` for what "not yet executed" means.
    pub model_fallbacks: Vec<RouteTarget>,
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
