use async_trait::async_trait;

use super::ds::{PolicyError, RoutedChatCompletionRequest};
use crate::api::v1::models::ChatCompletionRequest;

/**
Defines how the gateway evaluates policies for a data-plane request.

V1 policy evaluation begins with model aliases and provider routing (see
`ModelRoutingPolicyService`). It can later include authorization — for example, checking whether
the already-authenticated client is allowed to use the resolved model — and other policy
decisions such as governance.
*/
#[async_trait]
pub trait PolicyService: Send + Sync {
    async fn route(
        &self,
        request: ChatCompletionRequest,
    ) -> Result<RoutedChatCompletionRequest, PolicyError>;
}
