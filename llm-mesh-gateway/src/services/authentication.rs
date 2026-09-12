use std::sync::Arc;

use async_trait::async_trait;
use thiserror::Error;

use crate::providers::ProviderChatCompletionRequest;

/// Failures produced while authenticating a data-plane caller.
#[derive(Debug, Error)]
pub enum AuthenticationError {
    #[error("authentication failed: {0}")]
    Rejected(String),
}

/// Defines how the gateway authenticates a data-plane caller.
///
/// The initial implementation passes requests through. A later implementation
/// will validate gateway API keys against the current configuration snapshot.
#[async_trait]
pub trait AuthenticationService: Send + Sync {
    async fn authenticate(
        &self,
        request: ProviderChatCompletionRequest,
    ) -> Result<ProviderChatCompletionRequest, AuthenticationError>;
}

/// Placeholder authentication implementation used until gateway API keys exist.
#[derive(Default)]
pub struct NoopAuthenticationService;

#[async_trait]
impl AuthenticationService for NoopAuthenticationService {
    async fn authenticate(
        &self,
        request: ProviderChatCompletionRequest,
    ) -> Result<ProviderChatCompletionRequest, AuthenticationError> {
        Ok(request)
    }
}

/// Creates the initial authentication service dependency.
pub fn default_authentication_service() -> Arc<dyn AuthenticationService> {
    Arc::new(NoopAuthenticationService)
}
