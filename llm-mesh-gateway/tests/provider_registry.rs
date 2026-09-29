use std::{collections::HashSet, sync::Arc};

use async_trait::async_trait;
use llm_mesh_gateway::{
    api::v1::models::{ChatCompletionRequest, ChatCompletionResponse},
    providers::{Provider, ProviderError, ProviderId, ProviderRegistry, UnknownProvider},
    services::{
        ModelCatalogSnapshotError, ModelRoutingSnapshotError, RawModelCatalogRecord,
        RawModelCatalogSnapshot, RawModelRoutingRecord, RawModelRoutingSnapshot,
        build_model_catalog_snapshot, build_model_routing_snapshot,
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
    assert_eq!(registry.configured(), HashSet::from([ProviderId::OpenAi]));

    let empty = ProviderRegistry::default();
    assert!(empty.get(ProviderId::OpenAi).is_none());
    assert!(empty.is_empty());
}

/// Verifies that routing rejects an alias whose provider has no adapter in this deployment.
#[test]
fn routing_builder_rejects_a_provider_without_an_adapter() {
    let error = build_model_routing_snapshot(
        RawModelRoutingSnapshot {
            routes: vec![RawModelRoutingRecord {
                alias: "small".to_owned(),
                provider: "openai".to_owned(),
                provider_model: "gpt-4o-mini".to_owned(),
            }],
        },
        &HashSet::new(),
    )
    .err()
    .unwrap();

    assert_eq!(
        error,
        ModelRoutingSnapshotError::UnconfiguredProvider {
            alias: "small".to_owned(),
            provider: ProviderId::OpenAi,
        }
    );
}

/// Verifies that the catalog rejects a model whose provider has no adapter in this deployment.
#[test]
fn model_catalog_builder_rejects_a_provider_without_an_adapter() {
    let error = build_model_catalog_snapshot(
        RawModelCatalogSnapshot {
            models: vec![RawModelCatalogRecord {
                model: "gpt-4o".to_owned(),
                provider: "openai".to_owned(),
                provider_model: "gpt-4o".to_owned(),
            }],
        },
        &HashSet::new(),
    )
    .err()
    .unwrap();

    assert_eq!(
        error,
        ModelCatalogSnapshotError::UnconfiguredProvider {
            model: "gpt-4o".to_owned(),
            provider: ProviderId::OpenAi,
        }
    );
}

/// Verifies that an unknown provider is still reported separately from an unconfigured one.
#[test]
fn routing_builder_separates_unknown_from_unconfigured() {
    let error = build_model_routing_snapshot(
        RawModelRoutingSnapshot {
            routes: vec![RawModelRoutingRecord {
                alias: "small".to_owned(),
                provider: "mystery".to_owned(),
                provider_model: "m".to_owned(),
            }],
        },
        &HashSet::from([ProviderId::OpenAi]),
    )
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
