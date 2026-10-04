use std::{sync::Arc, time::SystemTime};

use async_trait::async_trait;
use serde_json::json;
use uuid::Uuid;

use super::*;
use crate::stores::{
    ConfigurationStoreError, StoredClientAuthenticationRecord, StoredModelConfiguration,
    StoredModelRecord, StoredProviderRecord,
};

struct StaticConfigurationStore(StoredModelConfiguration);

#[async_trait]
impl ConfigurationStore for StaticConfigurationStore {
    async fn list_clients(
        &self,
    ) -> Result<Vec<StoredClientAuthenticationRecord>, ConfigurationStoreError> {
        Ok(Vec::new())
    }

    async fn load_model_configuration(
        &self,
    ) -> Result<StoredModelConfiguration, ConfigurationStoreError> {
        Ok(self.0.clone())
    }
}

fn stored_provider(id: u128, enabled: bool) -> StoredProviderRecord {
    StoredProviderRecord {
        id: Uuid::from_u128(id),
        name: format!("provider-{id}"),
        provider_type: "openai".to_owned(),
        base_url: Some("https://api.openai.com/v1".to_owned()),
        credential_reference: "OPENAI_API_KEY".to_owned(),
        region: None,
        enabled,
        timeout_ms: Some(60_000),
        max_retries: 0,
        settings: json!({"organization": "test"}),
        created_at: SystemTime::UNIX_EPOCH,
        updated_at: SystemTime::UNIX_EPOCH,
    }
}

fn stored_model(id: u128, provider_id: u128, name: &str, enabled: bool) -> StoredModelRecord {
    StoredModelRecord {
        id: Uuid::from_u128(id),
        provider_id: Uuid::from_u128(provider_id),
        name: name.to_owned(),
        display_name: Some(format!("{name} display name")),
        model_type: "chat".to_owned(),
        enabled,
        supports_streaming: false,
        supports_tools: true,
        supports_vision: false,
        context_window_tokens: Some(128_000),
        max_output_tokens: Some(16_384),
        input_token_price: None,
        cache_read_input_token_price: None,
        cache_write_input_token_price: None,
        output_token_price: None,
        price_per_tokens: 1_000_000,
        currency: "USD".to_owned(),
        settings: json!({"tier": "standard"}),
        created_at: SystemTime::UNIX_EPOCH,
        updated_at: SystemTime::UNIX_EPOCH,
    }
}

#[tokio::test]
async fn store_backed_source_returns_only_enabled_models_and_providers() {
    let source = StoreBackedModelCatalogSource::new(Arc::new(StaticConfigurationStore(
        StoredModelConfiguration {
            providers: vec![stored_provider(1, true), stored_provider(2, false)],
            models: vec![
                stored_model(10, 1, "enabled-model", true),
                stored_model(11, 1, "disabled-model", false),
                stored_model(12, 2, "disabled-provider-model", true),
            ],
        },
    )));

    let catalog = source.load_catalog().await.unwrap();

    assert_eq!(
        catalog.models,
        vec![RawModelCatalogRecord {
            model: "enabled-model".to_owned(),
            provider: "openai".to_owned(),
            provider_model: "enabled-model".to_owned(),
        }]
    );
}

#[tokio::test]
async fn store_backed_source_rejects_a_model_without_its_provider() {
    let source = StoreBackedModelCatalogSource::new(Arc::new(StaticConfigurationStore(
        StoredModelConfiguration {
            providers: Vec::new(),
            models: vec![stored_model(10, 1, "orphan-model", true)],
        },
    )));

    let error = source.load_catalog().await.unwrap_err();

    assert!(matches!(
        error,
        ConfigurationSourceError::InvalidData { .. }
    ));
}
