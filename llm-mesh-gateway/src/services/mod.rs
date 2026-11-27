#![allow(dead_code)] // Service implementations are wired when request middleware is introduced.

mod authentication;
mod budget;
mod model_catalog;
mod model_permissions;
mod policy;
mod provider;
mod rate_limit;
mod routing;
mod usage;

pub use authentication::{
    ApiKeyAuthenticationService, AuthenticatedClient, AuthenticationError, AuthenticationService,
    ClientApiKeyHash, ClientApiKeyHashError, ClientAuthenticationRecord, ClientIdentityProvider,
    ClientIdentitySnapshot, ClientIdentitySnapshotError, ClientIdentitySnapshotPublisher,
    ClientStatus, InMemoryClientIdentityProvider, RawClientAuthenticationRecord,
    RawClientAuthenticationSnapshot, build_client_identity_snapshot,
    default_authentication_service,
};
pub use budget::{
    BudgetPolicy, BudgetPolicyPublicationError, BudgetPolicyService, BudgetPolicySnapshot,
    BudgetPolicySnapshotError, BudgetPolicySnapshotPublisher, RawBudgetPolicyRecord,
    RawBudgetPolicySnapshot, build_budget_policy_snapshot,
};
pub use model_catalog::{
    InMemoryModelCatalogProvider, ModelCatalogEntry, ModelCatalogProvider, ModelCatalogSnapshot,
    ModelCatalogSnapshotError, ModelCatalogSnapshotPublisher, RawModelCatalogRecord,
    RawModelCatalogSnapshot, build_model_catalog_snapshot,
};
pub use model_permissions::{
    InMemoryModelPermissionProvider, ModelPermissionEffect, ModelPermissionProvider,
    ModelPermissionSnapshot, ModelPermissionSnapshotError, ModelPermissionSnapshotPublisher,
    RawModelPermissionRecord, RawModelPermissionSnapshot, build_model_permission_snapshot,
};
pub use policy::{
    AvailableModel, ModelRoutingPolicyService, PolicyError, PolicyService, RoutedModel,
    default_policy_service,
};
pub use provider::{InMemoryProviderService, ProviderService};
pub use rate_limit::{
    DefaultRateLimitService, InMemoryRateLimitPolicyProvider, RateLimitError, RateLimitPolicy,
    RateLimitPolicyProvider, RateLimitPolicySnapshot, RateLimitPolicySnapshotError,
    RateLimitPolicySnapshotPublisher, RateLimitService, RawRateLimitPolicyRecord,
    RawRateLimitPolicySnapshot, build_rate_limit_policy_snapshot, no_rate_limits,
};
pub use routing::{
    InMemoryModelRoutingProvider, ModelRoutingProvider, ModelRoutingSnapshot,
    ModelRoutingSnapshotError, ModelRoutingSnapshotPublisher, RawModelRoutingRecord,
    RawModelRoutingSnapshot, RouteTarget, build_model_routing_snapshot,
};
pub use usage::{
    RequestLimitContext, RequestLimitError, UsageLimitService, default_usage_limit_service,
};
