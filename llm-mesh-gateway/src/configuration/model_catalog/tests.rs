use std::sync::Arc;

use async_trait::async_trait;
use uuid::Uuid;

use super::*;
use crate::stores::{
    ConfigurationStoreError, StoredBudgetPolicyRecord, StoredClientAuthenticationRecord,
    StoredModelCatalogRecord, StoredModelPermissionRecord, StoredProviderConfigurationRecord,
    StoredRateLimitPolicyRecord,
};

struct StaticConfigurationStore(Vec<StoredModelCatalogRecord>);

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
        Ok(self.0.clone())
    }

    async fn load_budget_policies(
        &self,
    ) -> Result<Vec<StoredBudgetPolicyRecord>, ConfigurationStoreError> {
        Ok(Vec::new())
    }

    async fn load_model_permissions(
        &self,
    ) -> Result<Vec<StoredModelPermissionRecord>, ConfigurationStoreError> {
        Ok(Vec::new())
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
async fn store_backed_source_maps_catalog_records() {
    let model_id = uuid::Uuid::from_u128(1);
    let source = StoreBackedModelCatalogSource::new(Arc::new(StaticConfigurationStore(vec![
        StoredModelCatalogRecord {
            model_id,
            catalog_name: "local-openai/gpt-4o".to_owned(),
            model_name: "gpt-4o".to_owned(),
            provider_id: Uuid::from_u128(1),
            provider_type: "openai".to_owned(),
            created_at: 1_789_156_800,
        },
    ])));

    let catalog = source.load_catalog().await.unwrap();

    assert_eq!(
        catalog.models,
        vec![RawModelCatalogRecord {
            model_id,
            catalog_name: "local-openai/gpt-4o".to_owned(),
            provider_id: Uuid::from_u128(1),
            provider: "openai".to_owned(),
            provider_model: "gpt-4o".to_owned(),
            created_at: 1_789_156_800,
        }]
    );
}
