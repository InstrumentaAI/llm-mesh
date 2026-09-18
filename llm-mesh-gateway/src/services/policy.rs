use std::sync::Arc;

use async_trait::async_trait;
use thiserror::Error;

use crate::api::v1::models::ChatCompletionRequest;
use crate::providers::ProviderName;
use crate::services::model_catalog::{
    InMemoryModelCatalogProvider, ModelCatalogProvider, ModelCatalogSnapshot,
};
use crate::services::routing::{
    InMemoryModelRoutingProvider, ModelRoutingProvider, ModelRoutingSnapshot, RouteTarget,
};

/// A chat-completion request with its selected provider target.
#[derive(Debug)]
pub struct RoutedChatCompletionRequest {
    pub provider: ProviderName,
    pub request: ChatCompletionRequest,
    /// Fallback targets resolved in order; not yet executed on failure.
    pub model_fallbacks: Vec<RouteTarget>,
}

/// Failures produced while evaluating request and routing policy.
#[derive(Debug, Error)]
pub enum PolicyError {
    #[error("request policy rejected the request: {0}")]
    Rejected(String),
}

/// Defines how the gateway evaluates policies for a data-plane request.
///
/// V1 policy evaluation begins with model aliases and provider routing. It
/// can later include authorization, governance, and other policy decisions.
#[async_trait]
pub trait PolicyService: Send + Sync {
    async fn route(
        &self,
        request: ChatCompletionRequest,
    ) -> Result<RoutedChatCompletionRequest, PolicyError>;
}

/// Resolves a request's `model` and `model_fallbacks` names against the
/// current model-routing and model-catalog snapshots, per the
/// model-routing-and-aliasing RFC.
///
/// Resolution only: this does not retry across `model_fallbacks` targets on
/// failure, which the RFC assigns to the gateway's retry/failover policy.
pub struct ModelRoutingPolicyService {
    routing_provider: Arc<dyn ModelRoutingProvider>,
    catalog_provider: Arc<dyn ModelCatalogProvider>,
}

impl ModelRoutingPolicyService {
    pub fn new(
        routing_provider: Arc<dyn ModelRoutingProvider>,
        catalog_provider: Arc<dyn ModelCatalogProvider>,
    ) -> Self {
        Self {
            routing_provider,
            catalog_provider,
        }
    }

    /// Resolves a single alias or raw model name to a concrete target.
    ///
    /// An alias always takes priority. A name that is not a configured alias
    /// is only routed if it is a known model in the catalog; otherwise the
    /// name is rejected instead of being forwarded to a provider unchecked.
    fn resolve(
        routing: &ModelRoutingSnapshot,
        catalog: &ModelCatalogSnapshot,
        name: &str,
    ) -> Result<RouteTarget, PolicyError> {
        if let Some(target) = routing.target_for_alias(name) {
            return Ok(target.clone());
        }

        catalog
            .target_for_model(name)
            .cloned()
            .ok_or_else(|| PolicyError::Rejected(format!("unknown model '{name}'")))
    }
}

#[async_trait]
impl PolicyService for ModelRoutingPolicyService {
    async fn route(
        &self,
        mut request: ChatCompletionRequest,
    ) -> Result<RoutedChatCompletionRequest, PolicyError> {
        let routing = self.routing_provider.current_routes();
        let catalog = self.catalog_provider.current_models();

        let primary = Self::resolve(&routing, &catalog, &request.model)?;
        let model_fallbacks = request
            .model_fallbacks
            .iter()
            .map(|name| Self::resolve(&routing, &catalog, name))
            .collect::<Result<Vec<_>, _>>()?;

        request.model = primary.provider_model;

        Ok(RoutedChatCompletionRequest {
            provider: primary.provider,
            request,
            model_fallbacks,
        })
    }
}

/// Creates the initial policy service dependency, with no aliases or known
/// models configured.
pub fn default_policy_service() -> Arc<dyn PolicyService> {
    Arc::new(ModelRoutingPolicyService::new(
        Arc::new(InMemoryModelRoutingProvider::new(
            ModelRoutingSnapshot::default(),
        )),
        Arc::new(InMemoryModelCatalogProvider::new(
            ModelCatalogSnapshot::default(),
        )),
    ))
}
