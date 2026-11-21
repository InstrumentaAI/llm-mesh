use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use serde_json::json;
use uuid::Uuid;

use super::*;
use crate::{
    providers::{ProviderId, ProviderSnapshot, ProviderSnapshotPublisher},
    stores::{
        ConfigurationStoreError, StoredBudgetPolicyRecord, StoredClientAuthenticationRecord,
        StoredModelCatalogRecord, StoredModelPermissionRecord, StoredProviderConfigurationRecord,
        StoredRateLimitPolicyRecord,
    },
};

struct StaticConfigurationStore(Vec<StoredProviderConfigurationRecord>);

#[derive(Default)]
struct RecordingProviderPublisher(Mutex<Option<ProviderSnapshot>>);

impl ProviderSnapshotPublisher for RecordingProviderPublisher {
    fn publish(&self, providers: ProviderSnapshot) {
        *self.0.lock().unwrap() = Some(providers);
    }
}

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
async fn store_backed_source_reads_every_provider_field() {
    let source =
        StoreBackedProviderConfigurationSource::new(Arc::new(StaticConfigurationStore(vec![
            stored_provider(),
        ])));

    let providers = source.load_provider_configurations().await.unwrap();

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

#[tokio::test]
async fn loader_constructs_and_publishes_enabled_provider_adapter() {
    let mut provider = stored_provider();
    provider.credential_reference = "CARGO_MANIFEST_DIR".to_owned();
    let publisher = Arc::new(RecordingProviderPublisher::default());
    let loader = ProviderConfigurationLoader::from_store(
        Arc::new(StaticConfigurationStore(vec![provider])),
        publisher.clone(),
    );

    ConfigurationLoader::load(&loader).await.unwrap();

    let published = publisher.0.lock().unwrap();
    let provider = published
        .as_ref()
        .unwrap()
        .get(&Uuid::from_u128(1))
        .unwrap();
    assert_eq!(provider.id(), ProviderId::OpenAi);
}

#[tokio::test]
async fn loader_does_not_publish_partial_snapshot() {
    let mut valid = stored_provider();
    valid.credential_reference = "CARGO_MANIFEST_DIR".to_owned();
    let mut unsupported = stored_provider();
    unsupported.id = Uuid::from_u128(2);
    unsupported.name = "unsupported".to_owned();
    unsupported.provider_type = "anthropic".to_owned();
    let publisher = Arc::new(RecordingProviderPublisher::default());
    let loader = ProviderConfigurationLoader::from_store(
        Arc::new(StaticConfigurationStore(vec![valid, unsupported])),
        publisher.clone(),
    );

    let error = ConfigurationLoader::load(&loader).await.unwrap_err();

    assert!(matches!(
        error,
        ConfigurationLoaderError::InvalidProviderConfiguration(
            ProviderConfigurationError::UnsupportedProvider { .. }
        )
    ));
    assert!(publisher.0.lock().unwrap().is_none());
}

#[tokio::test]
async fn disabled_provider_does_not_require_runtime_credentials() {
    let mut provider = stored_provider();
    provider.enabled = false;
    provider.credential_reference = "LLM_MESH_MISSING_DISABLED_PROVIDER_KEY".to_owned();
    let publisher = Arc::new(RecordingProviderPublisher::default());
    let loader = ProviderConfigurationLoader::from_store(
        Arc::new(StaticConfigurationStore(vec![provider])),
        publisher.clone(),
    );

    ConfigurationLoader::load(&loader).await.unwrap();

    assert!(publisher.0.lock().unwrap().as_ref().unwrap().is_empty());
}
