use async_trait::async_trait;

use super::ProviderError;
use crate::api::v1::models::{ChatCompletionRequest, ChatCompletionResponse};

/// Providers known by the initial gateway implementation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProviderName {
    OpenAi,
}

impl ProviderName {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OpenAi => "openai",
        }
    }
}

/// Common interface implemented by every LLM provider.
#[async_trait]
pub trait Provider: Send + Sync {
    fn name(&self) -> ProviderName;

    async fn chat_completion(
        &self,
        request: &ChatCompletionRequest,
    ) -> Result<ChatCompletionResponse, ProviderError>;
}
