use std::fmt;

use async_trait::async_trait;
use thiserror::Error;

use super::ProviderError;
use crate::api::v1::models::{ChatCompletionRequest, ChatCompletionResponse};

/// Identifies a provider the gateway can route to.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ProviderId {
    OpenAi,
}

/**
Provides the closed set of provider identities and conversions to and from configuration text.

Parsing is derived from [`ProviderId::as_str`] so a name can never format one way and parse
another. Adding a variant fails to compile in two places: the exhaustive `as_str` match, and the
fixed length of [`ProviderId::ALL`].
*/
impl ProviderId {
    /// Every provider the gateway knows, used to parse and to enumerate configuration.
    pub const ALL: [Self; 1] = [Self::OpenAi];

    /// Returns how this provider is written in configuration rows and log lines.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OpenAi => "openai",
        }
    }
}

impl fmt::Display for ProviderId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// Failure returned when configuration names a provider the gateway does not know.
#[derive(Debug, Error, Eq, PartialEq)]
#[error("unknown provider '{0}'")]
pub struct UnknownProvider(pub String);

/**
Parses a provider name from configuration text.

Surrounding whitespace and letter case are normalised here so every caller reading a provider
from storage applies the same rules.
*/
impl TryFrom<&str> for ProviderId {
    type Error = UnknownProvider;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        let normalized = value.trim().to_ascii_lowercase();
        Self::ALL
            .into_iter()
            .find(|provider| provider.as_str() == normalized)
            .ok_or_else(|| UnknownProvider(value.to_owned()))
    }
}

/// Common interface implemented by every LLM provider.
#[async_trait]
pub trait Provider: Send + Sync {
    fn id(&self) -> ProviderId;

    async fn chat_completion(
        &self,
        request: &ChatCompletionRequest,
    ) -> Result<ChatCompletionResponse, ProviderError>;
}
