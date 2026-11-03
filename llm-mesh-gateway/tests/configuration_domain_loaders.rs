use std::sync::Arc;

use async_trait::async_trait;
use llm_mesh_gateway::{
    configuration::{
        ConfigurationLoader, ConfigurationSourceError, ModelCatalogConfigurationLoader,
        ModelCatalogSource, ModelRoutingConfigurationLoader, ModelRoutingSource,
    },
    services::{
        InMemoryModelCatalogProvider, InMemoryModelRoutingProvider, ModelCatalogSnapshotError,
        ModelRoutingPolicyService, ModelRoutingSnapshotError, ModelType, PolicyService,
        RawModelCatalogRecord, RawModelCatalogSnapshot, RawModelRoutingRecord,
        RawModelRoutingSnapshot, build_model_catalog_snapshot, build_model_routing_snapshot,
    },
};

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
    );
    let model_loader = ModelCatalogConfigurationLoader::new(
        Arc::new(StaticModelCatalogSource(RawModelCatalogSnapshot {
            models: vec![RawModelCatalogRecord {
                model: "gpt-4o".to_owned(),
                provider: "openai".to_owned(),
                provider_model: "gpt-4o".to_owned(),
                model_type: "chat".to_owned(),
            }],
        })),
        models.clone(),
    );
    let policy = ModelRoutingPolicyService::new(routes, models);

    routing_loader.load().await.unwrap();
    model_loader.load().await.unwrap();

    let alias = policy.route_model("small", &[]).await.unwrap();
    let raw_model = policy.route_model("gpt-4o", &[]).await.unwrap();
    assert_eq!(alias.provider_model, "gpt-4o-mini");
    assert_eq!(raw_model.provider_model, "gpt-4o");
}

#[test]
fn routing_builder_rejects_duplicate_aliases() {
    let error = build_model_routing_snapshot(RawModelRoutingSnapshot {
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
    })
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
    let error = build_model_catalog_snapshot(RawModelCatalogSnapshot {
        models: vec![
            RawModelCatalogRecord {
                model: "gpt-4o".to_owned(),
                provider: "openai".to_owned(),
                provider_model: "first".to_owned(),
                model_type: "chat".to_owned(),
            },
            RawModelCatalogRecord {
                model: "gpt-4o".to_owned(),
                provider: "openai".to_owned(),
                provider_model: "second".to_owned(),
                model_type: "chat".to_owned(),
            },
        ],
    })
    .err()
    .unwrap();

    assert_eq!(
        error,
        ModelCatalogSnapshotError::DuplicateModel {
            model: "gpt-4o".to_owned()
        }
    );
}

#[test]
fn model_catalog_builder_rejects_unsupported_model_types() {
    let error = build_model_catalog_snapshot(RawModelCatalogSnapshot {
        models: vec![RawModelCatalogRecord {
            model: "gpt-4o".to_owned(),
            provider: "openai".to_owned(),
            provider_model: "gpt-4o".to_owned(),
            model_type: "completion".to_owned(),
        }],
    })
    .err()
    .unwrap();

    assert_eq!(
        error,
        ModelCatalogSnapshotError::UnsupportedModelType {
            model: "gpt-4o".to_owned(),
            model_type: "completion".to_owned(),
        }
    );
}

#[test]
fn model_catalog_builder_normalizes_model_type_case_and_whitespace() {
    let snapshot = build_model_catalog_snapshot(RawModelCatalogSnapshot {
        models: vec![RawModelCatalogRecord {
            model: "gpt-4o".to_owned(),
            provider: "openai".to_owned(),
            provider_model: "gpt-4o".to_owned(),
            model_type: " Chat ".to_owned(),
        }],
    })
    .unwrap();

    let target = snapshot.target_for_model("gpt-4o").unwrap();
    assert_eq!(
        snapshot.model_type_for_target(target),
        Some(ModelType::Chat)
    );
}

#[test]
fn model_catalog_builder_rejects_a_target_with_two_model_types() {
    let error = build_model_catalog_snapshot(RawModelCatalogSnapshot {
        models: vec![
            RawModelCatalogRecord {
                model: "a".to_owned(),
                provider: "openai".to_owned(),
                provider_model: "x".to_owned(),
                model_type: "chat".to_owned(),
            },
            RawModelCatalogRecord {
                model: "b".to_owned(),
                provider: "openai".to_owned(),
                provider_model: "x".to_owned(),
                model_type: "embedding".to_owned(),
            },
        ],
    })
    .err()
    .unwrap();

    assert_eq!(
        error,
        ModelCatalogSnapshotError::ConflictingModelType {
            model: "b".to_owned(),
            provider_model: "x".to_owned(),
        }
    );
}
