use std::sync::Arc;

use uuid::Uuid;

use crate::providers::Provider;
use crate::services::{
    ApiKeyAuthenticationService, AuthenticationService, BudgetPolicyService,
    ClientIdentitySnapshot, DefaultRateLimitService, InMemoryClientIdentityProvider,
    InMemoryModelCatalogProvider, InMemoryModelPermissionProvider, InMemoryModelRoutingProvider,
    InMemoryProviderService, InMemoryRateLimitPolicyProvider, ModelCatalogSnapshot,
    ModelPermissionSnapshot, ModelRoutingPolicyService, ModelRoutingSnapshot, PolicyService,
    ProviderService, RateLimitPolicySnapshot, RateLimitService, UsageLimitService,
    default_usage_limit_service,
};
use crate::stores::{RuntimeStores, UsageStoreBuildError, default_runtime_stores};

/// Shared dependencies available to request handlers and middleware.
///
/// Routes use these narrow service interfaces instead of directly depending on
/// infrastructure such as PostgreSQL, Redis, or configuration snapshots.
#[derive(Clone)]
#[allow(dead_code)] // Request middleware and handlers will consume these dependencies in a later change.
pub struct AppState {
    authentication_service: Arc<dyn AuthenticationService>,
    policy_service: Arc<dyn PolicyService>,
    usage_limit_service: Arc<dyn UsageLimitService>,
    rate_limit_service: Arc<dyn RateLimitService>,
    budget_policy_service: Option<Arc<BudgetPolicyService>>,
    provider_service: Arc<dyn ProviderService>,
    configuration: Option<ConfigurationSnapshotProviders>,
}

/// Independently replaceable snapshots shared by request services and configuration loaders.
#[derive(Clone)]
pub struct ConfigurationSnapshotProviders {
    client_identities: Arc<InMemoryClientIdentityProvider>,
    model_routing: Arc<InMemoryModelRoutingProvider>,
    model_catalog: Arc<InMemoryModelCatalogProvider>,
    model_permissions: Arc<InMemoryModelPermissionProvider>,
    rate_limit_policies: Arc<InMemoryRateLimitPolicyProvider>,
    providers: Arc<InMemoryProviderService>,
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
            model_permissions: Arc::new(InMemoryModelPermissionProvider::new(
                ModelPermissionSnapshot::default(),
            )),
            rate_limit_policies: Arc::new(InMemoryRateLimitPolicyProvider::new(
                RateLimitPolicySnapshot::default(),
            )),
            providers: Arc::new(InMemoryProviderService::default()),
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

    pub fn model_permissions(&self) -> Arc<InMemoryModelPermissionProvider> {
        Arc::clone(&self.model_permissions)
    }

    pub fn rate_limit_policies(&self) -> Arc<InMemoryRateLimitPolicyProvider> {
        Arc::clone(&self.rate_limit_policies)
    }

    pub fn providers(&self) -> Arc<InMemoryProviderService> {
        Arc::clone(&self.providers)
    }

    /// Returns whether every serving provider has published its initial validated snapshot.
    pub fn is_ready(&self) -> bool {
        self.client_identities.is_ready()
            && self.model_routing.is_ready()
            && self.model_catalog.is_ready()
            && self.model_permissions.is_ready()
            && self.rate_limit_policies.is_ready()
            && self.providers.is_ready()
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
        let stores = default_runtime_stores().await?;

        Ok(Self::from_defaults_with_configuration_and_stores(
            configuration,
            stores,
        ))
    }

    /// Creates default services over an already constructed shared runtime store.
    pub fn from_defaults_with_configuration_and_stores(
        configuration: ConfigurationSnapshotProviders,
        stores: RuntimeStores,
    ) -> Self {
        // Each managed in-memory configuration domain owns an independent atomic snapshot. The empty
        // snapshots fail closed until their configuration workers publish validated data.
        let authentication_service = Arc::new(ApiKeyAuthenticationService::new(
            configuration.client_identities(),
        ));
        let policy_service = Arc::new(ModelRoutingPolicyService::with_permissions(
            configuration.model_routing(),
            configuration.model_catalog(),
            configuration.model_permissions(),
        ));

        let rate_limit_service = Arc::new(DefaultRateLimitService::new(
            configuration.rate_limit_policies(),
            stores.rate_limit,
        ));

        Self::new(
            authentication_service,
            policy_service,
            default_usage_limit_service(stores.usage),
            rate_limit_service,
            configuration.providers(),
        )
        .with_configuration_snapshot_providers(configuration)
    }

    /// Creates application state from the gateway's shared services.
    pub fn new(
        authentication_service: Arc<dyn AuthenticationService>,
        policy_service: Arc<dyn PolicyService>,
        usage_limit_service: Arc<dyn UsageLimitService>,
        rate_limit_service: Arc<dyn RateLimitService>,
        provider_service: Arc<dyn ProviderService>,
    ) -> Self {
        Self {
            authentication_service,
            policy_service,
            usage_limit_service,
            rate_limit_service,
            budget_policy_service: None,
            provider_service,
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

    /// Installs the service whose initial Redis publication participates in readiness.
    pub fn with_budget_policy_service(
        mut self,
        budget_policy_service: Arc<BudgetPolicyService>,
    ) -> Self {
        self.budget_policy_service = Some(budget_policy_service);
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

    /// Returns the service that admits requests and records their usage.
    pub fn usage_limit_service(&self) -> &dyn UsageLimitService {
        self.usage_limit_service.as_ref()
    }

    /// Returns the service that limits how many requests each client may make.
    pub fn rate_limit_service(&self) -> &dyn RateLimitService {
        self.rate_limit_service.as_ref()
    }

    /// Returns the adapter for a routed provider, or `None` when it is not configured here.
    pub fn provider(&self, provider_id: Uuid) -> Option<Arc<dyn Provider>> {
        self.provider_service.provider(provider_id)
    }

    /** Returns whether every required configuration domain has completed its initial load. */
    pub fn is_configuration_ready(&self) -> bool {
        let snapshots_ready = self
            .configuration
            .as_ref()
            .is_some_and(ConfigurationSnapshotProviders::is_ready);
        let budget_policies_ready = self
            .budget_policy_service
            .as_ref()
            .is_none_or(|service| service.is_ready());

        snapshots_ready && budget_policies_ready
    }
}
