use std::fmt;

use async_trait::async_trait;
use thiserror::Error;

use super::ProviderError;
use crate::api::v1::models::{ChatCompletionRequest, ChatCompletionResponse};

/// Providers known by the initial gateway implementation.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ProviderName {
    OpenAi,
}

/**
Provides the closed set of provider names and conversions to and from configuration text.

Parsing is derived from [`ProviderName::as_str`] so a name can never format one way and parse
another. Adding a variant fails to compile in two places: the exhaustive `as_str` match, and the
fixed length of [`ProviderName::ALL`].
*/
impl ProviderName {
    /// Every provider the gateway can name, used to parse and to enumerate configuration.
    pub const ALL: [Self; 1] = [Self::OpenAi];

    /// Returns the stable configuration and log spelling of this provider.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OpenAi => "openai",
        }
    }
}

impl fmt::Display for ProviderName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// Failure returned when configuration names a provider the gateway does not know.
#[derive(Debug, Error, Eq, PartialEq)]
#[error("unknown provider '{0}'")]
pub struct UnknownProviderName(pub String);

/**
Parses a provider name from configuration text.

Surrounding whitespace and letter case are normalised here so every caller reading a provider
from storage applies the same rules.
*/
impl TryFrom<&str> for ProviderName {
    type Error = UnknownProviderName;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        let normalized = value.trim().to_ascii_lowercase();
        Self::ALL
            .into_iter()
            .find(|provider| provider.as_str() == normalized)
            .ok_or_else(|| UnknownProviderName(value.to_owned()))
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
