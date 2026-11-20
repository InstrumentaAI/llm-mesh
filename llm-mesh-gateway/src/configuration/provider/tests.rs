use std::sync::Arc;

use async_trait::async_trait;
use serde_json::json;
use uuid::Uuid;

use super::*;
use crate::services::{
    InMemoryProviderConfigurationProvider, ProviderConfigurationProvider,
    ProviderConfigurationSnapshot,
};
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
        timeout_ms: Some(30_000),
        max_retries: 2,
        settings: json!({ "api_version": "2026-10-01" }),
    }
}

#[tokio::test]
async fn store_backed_source_maps_provider_records() {
    let source =
        StoreBackedProviderConfigurationSource::new(Arc::new(StaticConfigurationStore(vec![
            stored_provider(),
        ])));

    let snapshot = source.load_provider_configurations().await.unwrap();

    assert_eq!(
        snapshot.providers,
        vec![RawProviderConfigurationRecord::from(stored_provider())]
    );
}

#[tokio::test]
async fn loader_validates_and_publishes_provider_configuration() {
    let publisher = Arc::new(InMemoryProviderConfigurationProvider::new(
        ProviderConfigurationSnapshot::default(),
    ));
    let loader = ProviderConfigurationLoader::from_store(
        Arc::new(StaticConfigurationStore(vec![stored_provider()])),
        publisher.clone(),
    );

    loader.load().await.unwrap();

    let snapshot = publisher.current_provider_configurations();
    let provider = snapshot.provider(Uuid::from_u128(1)).unwrap();
    assert_eq!(provider.name, "primary-openai");
    assert_eq!(provider.credential_reference, "OPENAI_API_KEY");
    assert_eq!(provider.settings["api_version"], "2026-10-01");
    assert!(publisher.is_ready());
}
