use std::sync::Arc;

use async_trait::async_trait;
use uuid::Uuid;

use super::*;
use crate::stores::{
    ConfigurationStoreError, StoredBudgetPolicyRecord, StoredClientAuthenticationRecord,
    StoredModelCatalogRecord, StoredModelPermissionRecord, StoredProviderConfigurationRecord,
    StoredRateLimitPolicyRecord,
};

struct StaticConfigurationStore(Vec<StoredRateLimitPolicyRecord>);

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
        Ok(Vec::new())
    }

    async fn load_rate_limit_policies(
        &self,
    ) -> Result<Vec<StoredRateLimitPolicyRecord>, ConfigurationStoreError> {
        Ok(self.0.clone())
    }

    async fn load_provider_configurations(
        &self,
    ) -> Result<Vec<StoredProviderConfigurationRecord>, ConfigurationStoreError> {
        Ok(Vec::new())
    }
}

#[tokio::test]
async fn store_backed_source_maps_policy_records() {
    let source = StoreBackedRateLimitPolicySource::new(Arc::new(StaticConfigurationStore(vec![
        StoredRateLimitPolicyRecord {
            id: Uuid::from_u128(10),
            client_id: Uuid::from_u128(1),
            limit_value: 10,
            window_seconds: 1,
        },
    ])));

    let policies = source.load_policies().await.unwrap();

    assert_eq!(
        policies.policies,
        vec![RawRateLimitPolicyRecord {
            id: Uuid::from_u128(10),
            client_id: Uuid::from_u128(1),
            limit_value: 10,
            window_seconds: 1,
        }]
    );
}
