use async_trait::async_trait;

use super::*;
use crate::services::{
    InMemoryModelPermissionProvider, ModelPermissionEffect, ModelPermissionProvider,
    ModelPermissionSnapshot,
};
use crate::stores::{
    ConfigurationStoreError, StoredBudgetPolicyRecord, StoredClientAuthenticationRecord,
    StoredModelCatalogRecord, StoredProviderConfigurationRecord, StoredRateLimitPolicyRecord,
};
use uuid::Uuid;

struct StaticConfigurationStore(Vec<StoredModelPermissionRecord>);

#[async_trait]
impl ConfigurationStore for StaticConfigurationStore {
    async fn list_clients(
        &self,
    ) -> Result<Vec<StoredClientAuthenticationRecord>, ConfigurationStoreError> {
        Ok(Vec::new())
    }

    async fn load_model_catalog(
        &self,
    ) -> Result<Vec<StoredModelCatalogRecord>, ConfigurationStoreError> {
        Ok(Vec::new())
    }

    async fn load_budget_policies(
        &self,
    ) -> Result<Vec<StoredBudgetPolicyRecord>, ConfigurationStoreError> {
        Ok(Vec::new())
    }

    async fn load_model_permissions(
        &self,
    ) -> Result<Vec<StoredModelPermissionRecord>, ConfigurationStoreError> {
        Ok(self.0.clone())
    }

    async fn load_rate_limit_policies(
        &self,
    ) -> Result<Vec<StoredRateLimitPolicyRecord>, ConfigurationStoreError> {
        Ok(Vec::new())
    }

    async fn load_provider_configurations(
        &self,
    ) -> Result<Vec<StoredProviderConfigurationRecord>, ConfigurationStoreError> {
        Ok(Vec::new())
    }
}

#[tokio::test]
async fn store_backed_loader_publishes_permissions() {
    let client_id = Uuid::from_u128(1);
    let model_id = Uuid::from_u128(2);
    let provider = Arc::new(InMemoryModelPermissionProvider::new(
        ModelPermissionSnapshot::default(),
    ));
    let loader = ModelPermissionConfigurationLoader::from_store(
        Arc::new(StaticConfigurationStore(vec![
            StoredModelPermissionRecord {
                client_id,
                model_id,
                effect: "allow".to_owned(),
            },
        ])),
        provider.clone(),
    );

    loader.load().await.unwrap();

    assert!(provider.is_ready());
    assert_eq!(
        provider
            .current_permissions()
            .effect_for(client_id, model_id),
        Some(ModelPermissionEffect::Allow)
    );
}

#[tokio::test]
async fn empty_store_result_publishes_an_empty_ready_snapshot() {
    let provider = Arc::new(InMemoryModelPermissionProvider::new(
        ModelPermissionSnapshot::default(),
    ));
    let loader = ModelPermissionConfigurationLoader::from_store(
        Arc::new(StaticConfigurationStore(Vec::new())),
        provider.clone(),
    );

    loader.load().await.unwrap();

    assert!(provider.is_ready());
    assert_eq!(
        provider
            .current_permissions()
            .effect_for(Uuid::from_u128(1), Uuid::from_u128(2)),
        None
    );
}
