use std::sync::Arc;

use async_trait::async_trait;

use super::ds::{AvailableModel, ModelRoutingPolicyService, PolicyError, RoutedModel};
use super::utils::PolicyService;
use crate::services::model_catalog::{
    InMemoryModelCatalogProvider, ModelCatalogProvider, ModelCatalogSnapshot,
};
use crate::services::routing::{
    InMemoryModelRoutingProvider, ModelRoutingProvider, ModelRoutingSnapshot, RouteTarget,
};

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
    /// Returns the raw models currently published in the model catalog.
    fn list_models(&self) -> Vec<AvailableModel> {
        self.catalog_provider
            .current_models()
            .models()
            .map(|(id, model)| AvailableModel {
                id: id.to_owned(),
                provider: model.provider(),
                created_at: model.created_at(),
            })
            .collect()
    }

    /**
    Resolves `model` and `model_fallbacks` to concrete provider targets.

    Resolution only: on a primary-target failure, nothing here retries against
    `model_fallbacks` — the resolved list is attached to the routed request and returned
    unused. Actually retrying across it belongs to the gateway's retry/failover policy, a
    separate concern the model-routing-and-aliasing RFC assigns elsewhere.
    */
    async fn route_model(
        &self,
        model: &str,
        model_fallbacks: &[String],
    ) -> Result<RoutedModel, PolicyError> {
        let routing = self.routing_provider.current_routes();
        let catalog = self.catalog_provider.current_models();

        let primary = Self::resolve(&routing, &catalog, model)?;
        let model_fallbacks = model_fallbacks
            .iter()
            .map(|name| Self::resolve(&routing, &catalog, name))
            .collect::<Result<Vec<_>, _>>()?;

        Ok(RoutedModel {
            provider_id: primary.provider_id,
            provider: primary.provider,
            provider_model: primary.provider_model,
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
