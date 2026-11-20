use std::{collections::HashMap, fmt, sync::Arc};

use async_trait::async_trait;
use futures_util::stream::BoxStream;
use serde_json::Value;
use thiserror::Error;
use uuid::Uuid;

use super::ProviderError;
use crate::api::v1::models::{
    ChatCompletionChunk, ChatCompletionRequest, ChatCompletionResponse, DecisionRequest,
    DecisionResponse, EmbeddingRequest, EmbeddingResponse, ModelResponse, ResponseRequest,
};

/// A provider-independent event emitted while a chat completion is streaming.
#[derive(Debug)]
pub enum ChatCompletionStreamEvent {
    Delta(Box<ChatCompletionChunk>),
    Usage(u64),
    Done,
}

/// A lazily consumed stream of normalized provider events.
///
/// Provider adapters must end the stream after emitting [`ChatCompletionStreamEvent::Done`] or an
/// error.
pub type ChatCompletionEventStream =
    BoxStream<'static, Result<ChatCompletionStreamEvent, ProviderError>>;

/// A provider-independent Responses API event with normalized usage metadata.
#[derive(Debug)]
pub struct ResponseStreamEvent {
    /// The canonical Responses API event forwarded to the gateway client.
    pub event: Value,
    /// Provider-reported usage when this event carries the final token count.
    pub total_tokens: Option<u64>,
}

/// A lazily consumed stream of normalized Responses API events.
pub type ResponseEventStream = BoxStream<'static, Result<ResponseStreamEvent, ProviderError>>;

/// Complete set of constructed provider adapters keyed by configured provider UUID.
pub type ProviderSnapshot = HashMap<Uuid, Arc<dyn Provider>>;

/// Publishes a complete set of provider adapters after every adapter is constructed successfully.
pub trait ProviderSnapshotPublisher: Send + Sync {
    fn publish(&self, providers: ProviderSnapshot);
}

/// Identifies a provider the gateway can route to.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ProviderId {
    OpenAi,
    // Anthropic,
    // Groq,
    //
    // A provider is whoever serves the request, not whoever made the model. An
    // open-weights model such as "meta-llama/Llama-3.3-70B-Instruct" can be hosted by any
    // number of providers -- Together, Fireworks, Groq, DeepInfra, Bedrock -- so the model
    // name on its own does not identify one.
}

/**
The providers the gateway knows, and how each one converts to and from the text kept in
configuration rows.

Each provider's text is written once, in `as_str`. Parsing searches [`ProviderId::ALL`] for the
provider whose `as_str` matches, so there is no second copy of the text that could fall out of
step with the first.

`ALL` and `as_str` are two separate lists of the same variants, so in principle they could
disagree. They cannot in practice, because adding a variant breaks both: `as_str` because
matching an enum must cover every variant, and `ALL` because its length is part of its type.
The commented-out lines below mark the three places a new provider is added.

Note that `[Self; N]` is doing real work. Relaxing it to `&'static [Self]` would compile and
silently drop the second check, leaving a forgotten variant unparseable at runtime.
*/
impl ProviderId {
    /// Every provider the gateway knows, used to parse and to enumerate configuration.
    pub const ALL: [Self; 1] = [
        Self::OpenAi,
        // Self::Groq,  (and the length above becomes 2)
    ];

    /// Returns how this provider is written in configuration rows and log lines.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OpenAi => "openai",
            // Self::Groq => "groq",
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

    async fn chat_completion_stream(
        &self,
        request: &ChatCompletionRequest,
    ) -> Result<ChatCompletionEventStream, ProviderError>;

    async fn decision(&self, request: &DecisionRequest) -> Result<DecisionResponse, ProviderError>;

    async fn embedding(
        &self,
        request: &EmbeddingRequest,
    ) -> Result<EmbeddingResponse, ProviderError>;

    async fn response(&self, request: &ResponseRequest) -> Result<ModelResponse, ProviderError>;

    async fn response_stream(
        &self,
        request: &ResponseRequest,
    ) -> Result<ResponseEventStream, ProviderError>;
}
