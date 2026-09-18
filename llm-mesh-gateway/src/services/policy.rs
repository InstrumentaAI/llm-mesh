use std::sync::Arc;

use async_trait::async_trait;
use thiserror::Error;

use crate::api::v1::models::ChatCompletionRequest;
use crate::providers::ProviderName;
use crate::services::routing::{
    InMemoryModelRoutingProvider, ModelRoutingProvider, ModelRoutingSnapshot, RouteTarget,
};

/// Providers reachable through the initial single-provider routing path.
///
/// Raw model names that are not a configured alias resolve here, since there
/// is no model catalog yet to validate them against a specific provider.
// TODO: check model catalog once one exists. Model catalog to be added into
// GatewaySnapshot.
const RAW_PASSTHROUGH_PROVIDER: ProviderName = ProviderName::OpenAi;

/// A chat-completion request with its selected provider target.
pub struct RoutedChatCompletionRequest {
    pub provider: ProviderName,
    pub request: ChatCompletionRequest,
    /// Fallback targets resolved in order; not yet executed on failure.
    pub model_fallbacks: Vec<RouteTarget>,
}

/// Failures produced while evaluating request and routing policy.
#[derive(Debug, Error)]
pub enum PolicyError {
    #[error("request policy rejected the request: {0}")]
    Rejected(String),
}

/// Defines how the gateway evaluates policies for a data-plane request.
///
/// V1 policy evaluation begins with model aliases and provider routing. It
/// can later include authorization, governance, and other policy decisions.
#[async_trait]
pub trait PolicyService: Send + Sync {
    async fn route(
        &self,
        request: ChatCompletionRequest,
    ) -> Result<RoutedChatCompletionRequest, PolicyError>;
}

/// Resolves a request's `model` and `model_fallbacks` names against the
/// current model-routing snapshot, per the model-routing-and-aliasing RFC.
///
/// Resolution only: this does not retry across `model_fallbacks` targets on
/// failure, which the RFC assigns to the gateway's retry/failover policy.
pub struct ModelRoutingPolicyService {
    routing_provider: Arc<dyn ModelRoutingProvider>,
}

impl ModelRoutingPolicyService {
    pub fn new(routing_provider: Arc<dyn ModelRoutingProvider>) -> Self {
        Self { routing_provider }
    }

    /// Resolves a single alias or raw model name to a concrete target.
    fn resolve(snapshot: &ModelRoutingSnapshot, name: &str) -> RouteTarget {
        match snapshot.target_for_alias(name) {
            Some(target) => target.clone(),
            None => RouteTarget {
                provider: RAW_PASSTHROUGH_PROVIDER,
                provider_model: name.to_owned(),
            },
        }
    }
}

#[async_trait]
impl PolicyService for ModelRoutingPolicyService {
    async fn route(
        &self,
        mut request: ChatCompletionRequest,
    ) -> Result<RoutedChatCompletionRequest, PolicyError> {
        let snapshot = self.routing_provider.current_routes();

        let primary = Self::resolve(&snapshot, &request.model);
        let model_fallbacks = request
            .model_fallbacks
            .iter()
            .map(|name| Self::resolve(&snapshot, name))
            .collect();

        request.model = primary.provider_model;

        Ok(RoutedChatCompletionRequest {
            provider: primary.provider,
            request,
            model_fallbacks,
        })
    }
}

/// Creates the initial policy service dependency, with no aliases configured.
pub fn default_policy_service() -> Arc<dyn PolicyService> {
    Arc::new(ModelRoutingPolicyService::new(Arc::new(
        InMemoryModelRoutingProvider::new(ModelRoutingSnapshot::default()),
    )))
}
