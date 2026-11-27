use async_trait::async_trait;
use uuid::Uuid;

use super::ds::{AvailableModel, PolicyError, RoutedModel};

/**
Defines how the gateway evaluates policies for a data-plane request.

V1 policy evaluation begins with model aliases and provider routing (see
`ModelRoutingPolicyService`). It can later include authorization — for example, checking whether
the already-authenticated client is allowed to use the resolved model — and other policy
decisions such as governance.
*/
#[async_trait]
pub trait PolicyService: Send + Sync {
    fn list_models(&self) -> Vec<AvailableModel>;

    /// Ensures the authenticated client can use one resolved concrete model.
    fn authorize_model(&self, client_id: Uuid, model_id: Uuid) -> Result<(), PolicyError>;

    async fn route_model(
        &self,
        model: &str,
        model_fallbacks: &[String],
    ) -> Result<RoutedModel, PolicyError>;
}
