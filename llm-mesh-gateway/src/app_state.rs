use std::sync::Arc;

use crate::providers::{Provider, ProviderName, ProviderRegistry, default_provider_registry};
use crate::services::{
    ApiKeyAuthenticationService, AuthenticationService, ClientIdentitySnapshot,
    InMemoryClientIdentityProvider, InMemoryModelCatalogProvider, InMemoryModelRoutingProvider,
    ModelCatalogSnapshot, ModelRoutingPolicyService, ModelRoutingSnapshot, PolicyService,
    UsageService, default_usage_service,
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
    providers: Arc<ProviderRegistry>,
    configuration: Option<ConfigurationSnapshotProviders>,
}

/// Independently replaceable snapshots shared by request services and configuration loaders.
#[derive(Clone)]
pub struct ConfigurationSnapshotProviders {
    client_identities: Arc<InMemoryClientIdentityProvider>,
    model_routing: Arc<InMemoryModelRoutingProvider>,
    model_catalog: Arc<InMemoryModelCatalogProvider>,
}

impl Default for ConfigurationSnapshotProviders {
    fn default() -> Self {
        Self {
            client_identities: Arc::new(InMemoryClientIdentityProvider::new(
                ClientIdentitySnapshot::default(),
            )),
            model_routing: Arc::new(InMemoryModelRoutingProvider::new(
                ModelRoutingSnapshot::default(),
            )),
            model_catalog: Arc::new(InMemoryModelCatalogProvider::new(
                ModelCatalogSnapshot::default(),
            )),
        }
    }
}

impl ConfigurationSnapshotProviders {
    pub fn client_identities(&self) -> Arc<InMemoryClientIdentityProvider> {
        Arc::clone(&self.client_identities)
    }

    pub fn model_routing(&self) -> Arc<InMemoryModelRoutingProvider> {
        Arc::clone(&self.model_routing)
    }

    pub fn model_catalog(&self) -> Arc<InMemoryModelCatalogProvider> {
        Arc::clone(&self.model_catalog)
    }

    /// Returns whether every serving provider has published its initial validated snapshot.
    pub fn is_ready(&self) -> bool {
        self.client_identities.is_ready()
            && self.model_routing.is_ready()
            && self.model_catalog.is_ready()
    }
}

#[allow(dead_code)] // Request middleware and handlers will consume these accessors in a later change.
impl AppState {
    /// Creates application state using the configured default dependencies.
    pub async fn from_defaults() -> Result<Self, UsageStoreBuildError> {
        Self::from_defaults_with_configuration(ConfigurationSnapshotProviders::default()).await
    }

    /// Creates default services over providers also supplied to configuration loaders.
    pub async fn from_defaults_with_configuration(
        configuration: ConfigurationSnapshotProviders,
    ) -> Result<Self, UsageStoreBuildError> {
        let usage_store = match default_usage_store().await {
            Ok(store) => store,
            Err(error) => return Err(error),
        };

        // Each managed configuration domain owns an independent atomic snapshot. The empty
        // snapshots fail closed until their configuration workers publish validated data.
        let authentication_service = Arc::new(ApiKeyAuthenticationService::new(
            configuration.client_identities(),
        ));
        let policy_service = Arc::new(ModelRoutingPolicyService::new(
            configuration.model_routing(),
            configuration.model_catalog(),
        ));

        Ok(Self::new(
            authentication_service,
            policy_service,
            default_usage_service(usage_store),
            Arc::new(default_provider_registry()),
        )
        .with_configuration_snapshot_providers(configuration))
    }

    /// Creates application state from the gateway's shared services.
    pub fn new(
        authentication_service: Arc<dyn AuthenticationService>,
        policy_service: Arc<dyn PolicyService>,
        usage_service: Arc<dyn UsageService>,
        providers: Arc<ProviderRegistry>,
    ) -> Self {
        Self {
            authentication_service,
            policy_service,
            usage_service,
            providers,
            configuration: None,
        }
    }

    /** Installs the snapshot providers whose initial publications determine readiness. */
    pub fn with_configuration_snapshot_providers(
        mut self,
        configuration: ConfigurationSnapshotProviders,
    ) -> Self {
        self.configuration = Some(configuration);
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

    /// Returns the adapter for a routed provider, or `None` when it is not configured here.
    pub fn provider_for(&self, name: ProviderName) -> Option<&dyn Provider> {
        self.providers.get(name)
    }

    /// Returns the provider registry supplied to configuration loaders.
    pub fn providers(&self) -> Arc<ProviderRegistry> {
        Arc::clone(&self.providers)
    }

    /** Returns whether every required configuration domain has completed its initial load. */
    pub fn is_configuration_ready(&self) -> bool {
        self.configuration
            .as_ref()
            .is_some_and(ConfigurationSnapshotProviders::is_ready)
    }
}
