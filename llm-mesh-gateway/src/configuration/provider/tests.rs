use std::sync::Arc;

use async_trait::async_trait;
use serde_json::json;
use uuid::Uuid;

use super::*;
use crate::stores::{
    ConfigurationStoreError, StoredBudgetPolicyRecord, StoredClientAuthenticationRecord,
    StoredModelCatalogRecord, StoredModelPermissionRecord, StoredProviderConfigurationRecord,
    StoredRateLimitPolicyRecord,
};

struct StaticConfigurationStore(Vec<StoredProviderConfigurationRecord>);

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
        Ok(Vec::new())
    }

    async fn load_provider_configurations(
        &self,
    ) -> Result<Vec<StoredProviderConfigurationRecord>, ConfigurationStoreError> {
        Ok(self.0.clone())
    }
}

fn stored_provider() -> StoredProviderConfigurationRecord {
    StoredProviderConfigurationRecord {
        id: Uuid::from_u128(1),
        name: "primary-openai".to_owned(),
        provider_type: "openai".to_owned(),
        base_url: Some("https://api.openai.com/v1".to_owned()),
        credential_reference: "OPENAI_API_KEY".to_owned(),
        region: None,
        enabled: true,
        timeout_ms: Some(30_000),
        max_retries: 2,
        settings: json!({ "api_version": "2026-10-01" }),
    }
}

#[tokio::test]
async fn loader_reads_every_provider_field() {
    let loader = ProviderConfigurationLoader::from_store(Arc::new(StaticConfigurationStore(vec![
        stored_provider(),
    ])));

    let providers = loader.load().await.unwrap();

    assert_eq!(
        providers,
        vec![ProviderConfigurationRecord {
            id: Uuid::from_u128(1),
            name: "primary-openai".to_owned(),
            provider_type: "openai".to_owned(),
            base_url: Some("https://api.openai.com/v1".to_owned()),
            credential_reference: "OPENAI_API_KEY".to_owned(),
            region: None,
            enabled: true,
            timeout_ms: Some(30_000),
            max_retries: 2,
            settings: json!({ "api_version": "2026-10-01" }),
        }]
    );
}
