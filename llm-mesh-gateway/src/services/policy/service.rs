use std::sync::Arc;

use async_trait::async_trait;

use super::ds::{AvailableModel, ModelRoutingPolicyService, PolicyError, RoutedModel};
use super::utils::PolicyService;
use crate::services::model_catalog::{
    InMemoryModelCatalogProvider, ModelCatalogProvider, ModelCatalogSnapshot,
};
use crate::services::model_permissions::{
    InMemoryModelPermissionProvider, ModelPermissionEffect, ModelPermissionProvider,
    ModelPermissionSnapshot,
};
use crate::services::routing::{
    InMemoryModelRoutingProvider, ModelRoutingProvider, ModelRoutingSnapshot, RouteTarget,
};

impl ModelRoutingPolicyService {
    pub fn new(
        routing_provider: Arc<dyn ModelRoutingProvider>,
        catalog_provider: Arc<dyn ModelCatalogProvider>,
    ) -> Self {
        Self::with_permissions(
            routing_provider,
            catalog_provider,
            Arc::new(InMemoryModelPermissionProvider::new(
                ModelPermissionSnapshot::default(),
            )),
        )
    }

    /// Creates the policy service with the runtime client-to-model permission snapshot.
    pub fn with_permissions(
        routing_provider: Arc<dyn ModelRoutingProvider>,
        catalog_provider: Arc<dyn ModelCatalogProvider>,
        permission_provider: Arc<dyn ModelPermissionProvider>,
    ) -> Self {
        Self {
            routing_provider,
            catalog_provider,
            permission_provider,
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
        if let Some(model_id) = routing.model_id_for_alias(name) {
            return catalog
                .target_for_model_id(model_id)
                .cloned()
                .ok_or_else(|| {
                    PolicyError::Rejected(format!(
                        "model alias '{name}' references an unavailable model"
                    ))
                });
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

    /// Fails closed unless the current snapshot explicitly allows this client and model.
    fn authorize_model(
        &self,
        client_id: uuid::Uuid,
        model_id: uuid::Uuid,
    ) -> Result<(), PolicyError> {
        let permissions = self.permission_provider.current_permissions();
        match permissions.effect_for(client_id, model_id) {
            Some(ModelPermissionEffect::Allow) => Ok(()),
            Some(ModelPermissionEffect::Deny) | None => Err(PolicyError::ModelAccessDenied),
        }
    }

    /**
    Resolves `model` and `model_fallbacks` to concrete provider targets.

    This method only resolves configuration. API implementations decide whether and how to
    execute the returned fallback targets.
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
            model_id: primary.model_id,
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
