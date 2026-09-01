use std::sync::Arc;

/// Defines how the gateway authenticates a data-plane caller.
///
/// The first implementation is intentionally empty. A later implementation will
/// validate gateway API keys against the current configuration snapshot.
pub trait AuthenticationService: Send + Sync {}

/// Placeholder authentication implementation used until gateway API keys exist.
#[derive(Default)]
pub struct NoopAuthenticationService;

impl AuthenticationService for NoopAuthenticationService {}

/// Creates the initial authentication service dependency.
pub fn default_authentication_service() -> Arc<dyn AuthenticationService> {
    return Arc::new(NoopAuthenticationService);
}
