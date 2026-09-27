use std::{collections::HashSet, sync::Arc};

use async_trait::async_trait;
use llm_mesh_gateway::{
    api::v1::models::ChatCompletionRequest,
    configuration::{
        ConfigurationLoader, ConfigurationSourceError, ModelCatalogConfigurationLoader,
        ModelCatalogSource, ModelRoutingConfigurationLoader, ModelRoutingSource,
    },
    providers::ProviderName,
    services::{
        InMemoryModelCatalogProvider, InMemoryModelRoutingProvider, ModelCatalogSnapshotError,
        ModelRoutingPolicyService, ModelRoutingSnapshotError, PolicyService, RawModelCatalogRecord,
        RawModelCatalogSnapshot, RawModelRoutingRecord, RawModelRoutingSnapshot,
        build_model_catalog_snapshot, build_model_routing_snapshot,
    },
};
use serde_json::json;

/// The providers a test deployment can call; snapshot validation rejects anything else.
fn configured_openai() -> HashSet<ProviderName> {
    HashSet::from([ProviderName::OpenAi])
}

struct StaticRoutingSource(RawModelRoutingSnapshot);

#[async_trait]
impl ModelRoutingSource for StaticRoutingSource {
    async fn load_routes(&self) -> Result<RawModelRoutingSnapshot, ConfigurationSourceError> {
        Ok(self.0.clone())
    }
}

struct StaticModelCatalogSource(RawModelCatalogSnapshot);

#[async_trait]
impl ModelCatalogSource for StaticModelCatalogSource {
    async fn load_catalog(&self) -> Result<RawModelCatalogSnapshot, ConfigurationSourceError> {
        Ok(self.0.clone())
    }
}

fn request(model: &str) -> ChatCompletionRequest {
    serde_json::from_value(json!({
        "model": model,
        "messages": [{"role": "user", "content": "hello"}],
    }))
    .unwrap()
}

#[tokio::test]
async fn routing_and_model_loaders_publish_to_request_services() {
    let routes = Arc::new(InMemoryModelRoutingProvider::new(Default::default()));
    let models = Arc::new(InMemoryModelCatalogProvider::new(Default::default()));
    let routing_loader = ModelRoutingConfigurationLoader::new(
        Arc::new(StaticRoutingSource(RawModelRoutingSnapshot {
            routes: vec![RawModelRoutingRecord {
                alias: "small".to_owned(),
                provider: "openai".to_owned(),
                provider_model: "gpt-4o-mini".to_owned(),
            }],
        })),
        routes.clone(),
        configured_openai(),
    );
    let model_loader = ModelCatalogConfigurationLoader::new(
        Arc::new(StaticModelCatalogSource(RawModelCatalogSnapshot {
            models: vec![RawModelCatalogRecord {
                model: "gpt-4o".to_owned(),
                provider: "openai".to_owned(),
                provider_model: "gpt-4o".to_owned(),
            }],
        })),
        models.clone(),
        configured_openai(),
    );
    let policy = ModelRoutingPolicyService::new(routes, models);

    routing_loader.load().await.unwrap();
    model_loader.load().await.unwrap();

    let alias = policy.route(request("small")).await.unwrap();
    let raw_model = policy.route(request("gpt-4o")).await.unwrap();
    assert_eq!(alias.request.model, "gpt-4o-mini");
    assert_eq!(raw_model.request.model, "gpt-4o");
}

#[test]
fn routing_builder_rejects_duplicate_aliases() {
    let error = build_model_routing_snapshot(
        RawModelRoutingSnapshot {
            routes: vec![
                RawModelRoutingRecord {
                    alias: "small".to_owned(),
                    provider: "openai".to_owned(),
                    provider_model: "first".to_owned(),
                },
                RawModelRoutingRecord {
                    alias: "small".to_owned(),
                    provider: "openai".to_owned(),
                    provider_model: "second".to_owned(),
                },
            ],
        },
        &configured_openai(),
    )
    .err()
    .unwrap();

    assert_eq!(
        error,
        ModelRoutingSnapshotError::DuplicateAlias {
            alias: "small".to_owned()
        }
    );
}

#[test]
fn model_catalog_builder_rejects_duplicate_models() {
    let error = build_model_catalog_snapshot(
        RawModelCatalogSnapshot {
            models: vec![
                RawModelCatalogRecord {
                    model: "gpt-4o".to_owned(),
                    provider: "openai".to_owned(),
                    provider_model: "first".to_owned(),
                },
                RawModelCatalogRecord {
                    model: "gpt-4o".to_owned(),
                    provider: "openai".to_owned(),
                    provider_model: "second".to_owned(),
                },
            ],
        },
        &configured_openai(),
    )
    .err()
    .unwrap();

    assert_eq!(
        error,
        ModelCatalogSnapshotError::DuplicateModel {
            model: "gpt-4o".to_owned()
        }
    );
}
