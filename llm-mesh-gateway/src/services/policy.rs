use std::sync::Arc;

use async_trait::async_trait;
use thiserror::Error;

use crate::providers::{ProviderChatCompletionRequest, ProviderName};

/// A chat-completion request with its selected provider target.
pub struct RoutedChatCompletionRequest {
    pub provider: ProviderName,
    pub request: ProviderChatCompletionRequest,
}

/// Failures produced while evaluating request and routing policy.
#[derive(Debug, Error)]
pub enum PolicyError {
    #[error("request policy rejected the request: {0}")]
    Rejected(String),
}

/// Defines how the gateway evaluates policies for a data-plane request.
///
/// V1 policy evaluation will begin with model aliases and provider routing. It
/// can later include authorization, governance, and other policy decisions.
#[async_trait]
pub trait PolicyService: Send + Sync {
    async fn route(
        &self,
        request: ProviderChatCompletionRequest,
    ) -> Result<RoutedChatCompletionRequest, PolicyError>;
}

/// Placeholder policy implementation used until routing policies exist.
#[derive(Default)]
pub struct NoopPolicyService;

#[async_trait]
impl PolicyService for NoopPolicyService {
    async fn route(
        &self,
        request: ProviderChatCompletionRequest,
    ) -> Result<RoutedChatCompletionRequest, PolicyError> {
        Ok(RoutedChatCompletionRequest {
            provider: ProviderName::OpenAi,
            request,
        })
    }
}

/// Creates the initial policy service dependency.
pub fn default_policy_service() -> Arc<dyn PolicyService> {
    Arc::new(NoopPolicyService)
}
