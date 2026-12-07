use std::sync::Arc;

use async_trait::async_trait;
use llm_mesh_gateway::{
    configuration::{
        ConfigurationLoader, ConfigurationSourceError, ModelCatalogConfigurationLoader,
        ModelCatalogSource, ModelRoutingConfigurationLoader, ModelRoutingSource,
    },
    services::{
        InMemoryModelCatalogProvider, InMemoryModelPermissionProvider,
        InMemoryModelRoutingProvider, ModelCatalogSnapshotError, ModelPermissionSnapshot,
        ModelRoutingPolicyService, ModelRoutingSnapshotError, PolicyService, RawModelCatalogRecord,
        RawModelCatalogSnapshot, RawModelRoutingRecord, RawModelRoutingSnapshot,
        build_model_catalog_snapshot, build_model_routing_snapshot,
    },
};
use uuid::Uuid;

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
                model_id: Uuid::from_u128(2),
                alias: "small".to_owned(),
            }],
        })),
        routes.clone(),
    );
    let model_loader = ModelCatalogConfigurationLoader::new(
        Arc::new(StaticModelCatalogSource(RawModelCatalogSnapshot {
            models: vec![RawModelCatalogRecord {
                model_id: Uuid::from_u128(2),
                catalog_name: "local-openai/gpt-4o".to_owned(),
                provider_id: Uuid::from_u128(1),
                provider: "openai".to_owned(),
                provider_model: "gpt-4o".to_owned(),
                created_at: 1_789_156_800,
            }],
        })),
        models.clone(),
    );
    let policy = ModelRoutingPolicyService::with_permissions(
        routes,
        models,
        Arc::new(InMemoryModelPermissionProvider::new(
            ModelPermissionSnapshot::default(),
        )),
    );

    routing_loader.load().await.unwrap();
    model_loader.load().await.unwrap();

    let alias = policy.route_model("small", &[]).await.unwrap();
    let raw_model = policy
        .route_model("local-openai/gpt-4o", &[])
        .await
        .unwrap();
    assert_eq!(alias.provider_model, "gpt-4o");
    assert_eq!(raw_model.provider_model, "gpt-4o");
}

#[test]
fn routing_builder_rejects_duplicate_aliases() {
    let error = build_model_routing_snapshot(RawModelRoutingSnapshot {
        routes: vec![
            RawModelRoutingRecord {
                model_id: Uuid::from_u128(1),
                alias: "small".to_owned(),
            },
            RawModelRoutingRecord {
                model_id: Uuid::from_u128(2),
                alias: "small".to_owned(),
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
fn model_catalog_builder_rejects_duplicate_catalog_names() {
    let error = build_model_catalog_snapshot(RawModelCatalogSnapshot {
        models: vec![
            RawModelCatalogRecord {
                model_id: Uuid::from_u128(1),
                catalog_name: "local-openai/gpt-4o".to_owned(),
                provider_id: Uuid::from_u128(1),
                provider: "openai".to_owned(),
                provider_model: "first".to_owned(),
                created_at: 1_789_156_800,
            },
            RawModelCatalogRecord {
                model_id: Uuid::from_u128(2),
                catalog_name: "local-openai/gpt-4o".to_owned(),
                provider_id: Uuid::from_u128(1),
                provider: "openai".to_owned(),
                provider_model: "second".to_owned(),
                created_at: 1_789_156_800,
            },
        ],
    })
    .err()
    .unwrap();

    assert_eq!(
        error,
        ModelCatalogSnapshotError::DuplicateCatalogName {
            catalog_name: "local-openai/gpt-4o".to_owned()
        }
    );
}

#[test]
fn model_catalog_builder_accepts_the_same_provider_model_from_different_connections() {
    let snapshot = build_model_catalog_snapshot(RawModelCatalogSnapshot {
        models: vec![
            RawModelCatalogRecord {
                model_id: Uuid::from_u128(1),
                catalog_name: "local-openai/gpt-4o".to_owned(),
                provider_id: Uuid::from_u128(10),
                provider: "openai".to_owned(),
                provider_model: "gpt-4o".to_owned(),
                created_at: 1_789_156_800,
            },
            RawModelCatalogRecord {
                model_id: Uuid::from_u128(2),
                catalog_name: "azure-openai/gpt-4o".to_owned(),
                provider_id: Uuid::from_u128(20),
                provider: "openai".to_owned(),
                provider_model: "gpt-4o".to_owned(),
                created_at: 1_789_156_800,
            },
        ],
    })
    .unwrap();

    assert_eq!(
        snapshot
            .target_for_catalog_name("local-openai/gpt-4o")
            .unwrap()
            .provider_id,
        Uuid::from_u128(10)
    );
    assert_eq!(
        snapshot
            .target_for_catalog_name("azure-openai/gpt-4o")
            .unwrap()
            .provider_id,
        Uuid::from_u128(20)
    );
}

#[test]
fn model_catalog_builder_accepts_a_provider_model_containing_slashes() {
    let snapshot = build_model_catalog_snapshot(RawModelCatalogSnapshot {
        models: vec![RawModelCatalogRecord {
            model_id: Uuid::from_u128(1),
            catalog_name: "bedrock/meta-llama/Llama-3.3-70B-Instruct".to_owned(),
            provider_id: Uuid::from_u128(10),
            provider: "openai".to_owned(),
            provider_model: "meta-llama/Llama-3.3-70B-Instruct".to_owned(),
            created_at: 1_789_156_800,
        }],
    })
    .unwrap();

    assert_eq!(
        snapshot
            .target_for_catalog_name("bedrock/meta-llama/Llama-3.3-70B-Instruct")
            .unwrap()
            .provider_model,
        "meta-llama/Llama-3.3-70B-Instruct"
    );
}

#[test]
fn model_catalog_builder_rejects_duplicate_model_ids() {
    let model_id = Uuid::from_u128(1);
    let error = build_model_catalog_snapshot(RawModelCatalogSnapshot {
        models: vec![
            RawModelCatalogRecord {
                model_id,
                catalog_name: "local-openai/first".to_owned(),
                provider_id: Uuid::from_u128(1),
                provider: "openai".to_owned(),
                provider_model: "first".to_owned(),
                created_at: 1_789_156_800,
            },
            RawModelCatalogRecord {
                model_id,
                catalog_name: "local-openai/second".to_owned(),
                provider_id: Uuid::from_u128(1),
                provider: "openai".to_owned(),
                provider_model: "second".to_owned(),
                created_at: 1_789_156_800,
            },
        ],
    })
    .err()
    .unwrap();

    assert_eq!(
        error,
        ModelCatalogSnapshotError::DuplicateModelId { model_id }
    );
}
