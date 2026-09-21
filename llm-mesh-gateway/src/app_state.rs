use std::sync::Arc;

use crate::configuration::ConfigurationReadiness;
use crate::providers::{Provider, default_provider};
use crate::services::{
    ApiKeyAuthenticationService, AuthenticationService, ClientIdentityView, GatewaySnapshot,
    GatewaySnapshotProvider, InMemoryGatewaySnapshotProvider, ModelCatalogView,
    ModelRoutingPolicyService, ModelRoutingView, PolicyService, UsageService,
    default_usage_service,
};
use crate::stores::{UsageStoreBuildError, default_usage_store};

/// Shared dependencies available to request handlers and middleware.
///
/// Routes use these narrow service interfaces instead of directly depending on
/// infrastructure such as PostgreSQL, Redis, or configuration snapshots.
#[derive(Clone)]
#[allow(dead_code)] // Request middleware and handlers will consume these dependencies in a later change.
pub struct AppState {
    authentication_service: Arc<dyn AuthenticationService>,
    policy_service: Arc<dyn PolicyService>,
    usage_service: Arc<dyn UsageService>,
    provider: Arc<dyn Provider>,
    configuration_readiness: ConfigurationReadiness,
}

#[allow(dead_code)] // Request middleware and handlers will consume these accessors in a later change.
impl AppState {
    /// Creates application state using the configured default dependencies.
    pub async fn from_defaults() -> Result<Self, UsageStoreBuildError> {
        let usage_store = match default_usage_store().await {
            Ok(store) => store,
            Err(error) => return Err(error),
        };

        // Clients, routing, and the model catalog share one snapshot so a
        // configuration reload never leaves a request observing one domain
        // from a newer version than the other. All three are empty until the
        // configuration worker exists: authentication is fail-closed, and
        // routing is fail-closed too, since a raw model name is only routed
        // if it is a known model in the (currently empty) catalog.
        let snapshot_provider: Arc<dyn GatewaySnapshotProvider> = Arc::new(
            InMemoryGatewaySnapshotProvider::new(GatewaySnapshot::default()),
        );
        let authentication_service = Arc::new(ApiKeyAuthenticationService::new(Arc::new(
            ClientIdentityView::new(snapshot_provider.clone()),
        )));
        let policy_service = Arc::new(ModelRoutingPolicyService::new(
            Arc::new(ModelRoutingView::new(snapshot_provider.clone())),
            Arc::new(ModelCatalogView::new(snapshot_provider)),
        ));

        Ok(Self::new(
            authentication_service,
            policy_service,
            default_usage_service(usage_store),
            default_provider(),
        ))
    }

    /// Creates application state from the gateway's shared services.
    pub fn new(
        authentication_service: Arc<dyn AuthenticationService>,
        policy_service: Arc<dyn PolicyService>,
        usage_service: Arc<dyn UsageService>,
        provider: Arc<dyn Provider>,
    ) -> Self {
        Self {
            authentication_service,
            policy_service,
            usage_service,
            provider,
            configuration_readiness: ConfigurationReadiness::ready(),
        }
    }

    /** Replaces the readiness state with the one owned by the configuration manager. */
    pub fn with_configuration_readiness(
        mut self,
        configuration_readiness: ConfigurationReadiness,
    ) -> Self {
        self.configuration_readiness = configuration_readiness;
        self
    }

    /// Returns the service that authenticates data-plane callers.
    pub fn authentication_service(&self) -> &dyn AuthenticationService {
        self.authentication_service.as_ref()
    }

    /// Returns the service that evaluates request policies.
    pub fn policy_service(&self) -> &dyn PolicyService {
        self.policy_service.as_ref()
    }

    /// Returns the service that accounts for and limits caller usage.
    pub fn usage_service(&self) -> &dyn UsageService {
        self.usage_service.as_ref()
    }

    /// Returns the provider used by the initial single-provider routing path.
    pub fn provider(&self) -> &dyn Provider {
        self.provider.as_ref()
    }

    /** Returns whether every required configuration domain has completed its initial load. */
    pub fn is_configuration_ready(&self) -> bool {
        self.configuration_readiness.is_ready()
    }
}
