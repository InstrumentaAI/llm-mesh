mod error;
mod openai;
mod provider;
mod registry;

pub use error::{ProviderError, ProviderErrorKind};
pub use openai::default_provider_registry;
pub use provider::{
    ChatCompletionEventStream, ChatCompletionStreamEvent, Provider, ProviderId, ProviderSnapshot,
    ProviderSnapshotPublisher, ResponseEventStream, ResponseStreamEvent, UnknownProvider,
};
pub use registry::ProviderRegistry;

pub(crate) use openai::{OpenAiProvider, OpenAiProviderConfiguration};
