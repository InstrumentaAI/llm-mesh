#![allow(dead_code)] // Service implementations are wired when request middleware is introduced.

mod authentication;
mod model_catalog;
mod policy;
mod routing;
mod snapshot;
mod usage;

pub use authentication::{
    ApiKeyAuthenticationService, AuthenticatedClient, AuthenticationError, AuthenticationService,
    ClientApiKeyHash, ClientApiKeyHashError, ClientAuthenticationRecord, ClientIdentityProvider,
    ClientIdentitySnapshot, ClientIdentitySnapshotError, ClientIdentitySnapshotPublisher,
    ClientStatus, InMemoryClientIdentityProvider, RawClientAuthenticationRecord,
    RawClientAuthenticationSnapshot, build_client_identity_snapshot,
    default_authentication_service,
};
pub use model_catalog::{InMemoryModelCatalogProvider, ModelCatalogProvider, ModelCatalogSnapshot};
pub use policy::{
    ModelRoutingPolicyService, PolicyError, PolicyService, RoutedChatCompletionRequest,
    default_policy_service,
};
pub use routing::{
    InMemoryModelRoutingProvider, ModelRoutingProvider, ModelRoutingSnapshot, RouteTarget,
};
pub use snapshot::{
    ClientIdentityView, GatewaySnapshot, GatewaySnapshotProvider, InMemoryGatewaySnapshotProvider,
    ModelCatalogView, ModelRoutingView,
};
pub use usage::{UsageError, UsageService, default_usage_service};
