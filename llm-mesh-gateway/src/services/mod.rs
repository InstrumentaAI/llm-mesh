#![allow(dead_code)] // Service implementations are wired when request middleware is introduced.

mod authentication;
mod policy;
mod routing;
mod snapshot;
mod usage;

pub use authentication::{
    ApiKeyAuthenticationService, AuthenticatedClient, AuthenticationError, AuthenticationService,
    ClientApiKeyHash, ClientApiKeyHashError, ClientAuthenticationRecord, ClientIdentityProvider,
    ClientIdentitySnapshot, ClientStatus, InMemoryClientIdentityProvider,
    default_authentication_service,
};
pub use policy::{
    ModelRoutingPolicyService, PolicyError, PolicyService, RoutedChatCompletionRequest,
    default_policy_service,
};
pub use routing::{
    InMemoryModelRoutingProvider, ModelRoutingProvider, ModelRoutingSnapshot, RouteTarget,
};
pub use snapshot::{
    ClientIdentityView, GatewaySnapshot, GatewaySnapshotProvider, InMemoryGatewaySnapshotProvider,
    ModelRoutingView,
};
pub use usage::{UsageError, UsageService, default_usage_service};
