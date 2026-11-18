use std::sync::Arc;

use async_trait::async_trait;
use llm_mesh_gateway::{
    api::v1::models::{
        ChatCompletionRequest, ChatCompletionResponse, DecisionRequest, DecisionResponse,
        EmbeddingRequest, EmbeddingResponse, ModelResponse, ResponseRequest,
    },
    providers::{
        ChatCompletionEventStream, Provider, ProviderError, ProviderId, ProviderRegistry,
        ResponseEventStream, UnknownProvider,
    },
    services::{
        ModelRoutingSnapshotError, RawModelRoutingRecord, RawModelRoutingSnapshot,
        build_model_routing_snapshot,
    },
};

struct TestProvider(ProviderId);

#[async_trait]
impl Provider for TestProvider {
    fn id(&self) -> ProviderId {
        self.0
    }

    async fn chat_completion(
        &self,
        _request: &ChatCompletionRequest,
    ) -> Result<ChatCompletionResponse, ProviderError> {
        unreachable!("registry tests never dispatch a request")
    }

    async fn chat_completion_stream(
        &self,
        _request: &ChatCompletionRequest,
    ) -> Result<ChatCompletionEventStream, ProviderError> {
        unreachable!("registry tests never dispatch a request")
    }

    async fn decision(
        &self,
        _request: &DecisionRequest,
    ) -> Result<DecisionResponse, ProviderError> {
        unreachable!("registry tests never dispatch a request")
    }

    async fn embedding(
        &self,
        _request: &EmbeddingRequest,
    ) -> Result<EmbeddingResponse, ProviderError> {
        unreachable!("registry tests never dispatch a request")
    }

    async fn response(&self, _request: &ResponseRequest) -> Result<ModelResponse, ProviderError> {
        unreachable!("registry tests never dispatch a request")
    }

    async fn response_stream(
        &self,
        _request: &ResponseRequest,
    ) -> Result<ResponseEventStream, ProviderError> {
        unreachable!("registry tests never dispatch a request")
    }
}

/// Verifies that a provider name round-trips through its configuration spelling.
#[test]
fn provider_name_parses_its_own_spelling() {
    for provider in ProviderId::ALL {
        assert_eq!(ProviderId::try_from(provider.as_str()), Ok(provider));
    }
}

/// Verifies that surrounding whitespace and letter case are normalised when parsing.
#[test]
fn provider_name_normalises_whitespace_and_case() {
    assert_eq!(ProviderId::try_from("  OpenAI "), Ok(ProviderId::OpenAi));
}

/// Verifies that an unrecognised provider is reported rather than silently accepted.
#[test]
fn provider_name_rejects_an_unknown_value() {
    assert_eq!(
        ProviderId::try_from("anthropic"),
        Err(UnknownProvider("anthropic".to_owned()))
    );
}

/// Verifies that the registry resolves a configured adapter and reports an absent one.
#[test]
fn registry_resolves_only_configured_providers() {
    let registry =
        ProviderRegistry::new([Arc::new(TestProvider(ProviderId::OpenAi)) as Arc<dyn Provider>]);

    assert!(registry.get(ProviderId::OpenAi).is_some());

    let empty = ProviderRegistry::default();
    assert!(empty.get(ProviderId::OpenAi).is_none());
    assert!(empty.is_empty());
}

/// Verifies that routing rejects a provider the gateway has no code for.
#[test]
fn routing_builder_rejects_an_unknown_provider() {
    let error = build_model_routing_snapshot(RawModelRoutingSnapshot {
        routes: vec![RawModelRoutingRecord {
            model_id: uuid::Uuid::from_u128(1),
            alias: "small".to_owned(),
            provider: "mystery".to_owned(),
            provider_model: "m".to_owned(),
        }],
    })
    .err()
    .unwrap();

    assert_eq!(
        error,
        ModelRoutingSnapshotError::UnsupportedProvider {
            alias: "small".to_owned(),
            provider: "mystery".to_owned(),
        }
    );
}
