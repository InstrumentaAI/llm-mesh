use std::{env, sync::Arc, time::Duration};

use async_trait::async_trait;
use serde_json::Value;
use thiserror::Error;
use uuid::Uuid;

use crate::{
    providers::{
        OpenAiProvider, OpenAiProviderConfiguration, Provider, ProviderId, ProviderSnapshot,
        ProviderSnapshotPublisher,
    },
    stores::{ConfigurationStore, StoredProviderConfigurationRecord},
};

use super::{ConfigurationLoader, ConfigurationLoaderError, ConfigurationSourceError};

/// Provider connection data loaded before constructing a runtime adapter.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProviderConfigurationRecord {
    pub id: Uuid,
    pub name: String,
    pub provider_type: String,
    pub base_url: Option<String>,
    pub credential_reference: String,
    pub region: Option<String>,
    pub enabled: bool,
    pub timeout_ms: Option<i32>,
    pub max_retries: i32,
    pub settings: Value,
}

/// Invalid provider configuration that prevents a complete adapter snapshot from being built.
#[derive(Debug, Error)]
pub enum ProviderConfigurationError {
    #[error("provider `{provider}` has unsupported type `{provider_type}`")]
    UnsupportedProvider {
        provider: String,
        provider_type: String,
    },
    #[error(
        "credential reference `{credential_reference}` for provider `{provider}` is unavailable"
    )]
    CredentialUnavailable {
        provider: String,
        credential_reference: String,
        #[source]
        source: env::VarError,
    },
    #[error("credential reference `{credential_reference}` for provider `{provider}` is empty")]
    EmptyCredential {
        provider: String,
        credential_reference: String,
    },
    #[error("provider `{provider}` has invalid timeout `{timeout_ms}` milliseconds")]
    InvalidTimeout { provider: String, timeout_ms: i32 },
    #[error("provider `{provider}` setting `api_version` must be a string")]
    InvalidApiVersion { provider: String },
}

/// Reads provider connection data without deciding how it is used at runtime.
#[async_trait]
pub trait ProviderConfigurationSource: Send + Sync {
    async fn load_provider_configurations(
        &self,
    ) -> Result<Vec<ProviderConfigurationRecord>, ConfigurationSourceError>;
}

/// Loads provider configuration, constructs enabled adapters, and publishes them together.
pub struct ProviderConfigurationLoader {
    source: Arc<dyn ProviderConfigurationSource>,
    publisher: Arc<dyn ProviderSnapshotPublisher>,
}

struct StoreBackedProviderConfigurationSource {
    store: Arc<dyn ConfigurationStore>,
}

impl StoreBackedProviderConfigurationSource {
    fn new(store: Arc<dyn ConfigurationStore>) -> Self {
        Self { store }
    }
}

impl From<StoredProviderConfigurationRecord> for ProviderConfigurationRecord {
    fn from(record: StoredProviderConfigurationRecord) -> Self {
        Self {
            id: record.id,
            name: record.name,
            provider_type: record.provider_type,
            base_url: record.base_url,
            credential_reference: record.credential_reference,
            region: record.region,
            enabled: record.enabled,
            timeout_ms: record.timeout_ms,
            max_retries: record.max_retries,
            settings: record.settings,
        }
    }
}

#[async_trait]
impl ProviderConfigurationSource for StoreBackedProviderConfigurationSource {
    async fn load_provider_configurations(
        &self,
    ) -> Result<Vec<ProviderConfigurationRecord>, ConfigurationSourceError> {
        Ok(self
            .store
            .load_provider_configurations()
            .await?
            .into_iter()
            .map(Into::into)
            .collect())
    }
}

impl ProviderConfigurationLoader {
    pub fn new(
        source: Arc<dyn ProviderConfigurationSource>,
        publisher: Arc<dyn ProviderSnapshotPublisher>,
    ) -> Self {
        Self { source, publisher }
    }

    /// Creates a provider configuration loader backed by durable configuration storage.
    pub fn from_store(
        store: Arc<dyn ConfigurationStore>,
        publisher: Arc<dyn ProviderSnapshotPublisher>,
    ) -> Self {
        Self::new(
            Arc::new(StoreBackedProviderConfigurationSource::new(store)),
            publisher,
        )
    }
}

/**
Constructs one concrete provider adapter from a stored connection record.

The credential reference is resolved from the process environment at reload time; secret material
is never retained in PostgreSQL configuration records or snapshots.
*/
fn build_provider(
    record: &ProviderConfigurationRecord,
) -> Result<Arc<dyn Provider>, ProviderConfigurationError> {
    let provider_id = ProviderId::try_from(record.provider_type.as_str()).map_err(|_| {
        ProviderConfigurationError::UnsupportedProvider {
            provider: record.name.clone(),
            provider_type: record.provider_type.clone(),
        }
    })?;

    match provider_id {
        ProviderId::OpenAi => {
            let credential_reference = record.credential_reference.trim();
            let api_key = env::var(credential_reference).map_err(|source| {
                ProviderConfigurationError::CredentialUnavailable {
                    provider: record.name.clone(),
                    credential_reference: credential_reference.to_owned(),
                    source,
                }
            })?;
            if api_key.trim().is_empty() {
                return Err(ProviderConfigurationError::EmptyCredential {
                    provider: record.name.clone(),
                    credential_reference: credential_reference.to_owned(),
                });
            }

            let timeout = record
                .timeout_ms
                .map(|timeout_ms| {
                    u64::try_from(timeout_ms)
                        .ok()
                        .filter(|timeout_ms| *timeout_ms > 0)
                        .map(Duration::from_millis)
                        .ok_or_else(|| ProviderConfigurationError::InvalidTimeout {
                            provider: record.name.clone(),
                            timeout_ms,
                        })
                })
                .transpose()?;
            let api_version = match record.settings.get("api_version") {
                Some(Value::String(api_version)) => Some(api_version.clone()),
                Some(_) => {
                    return Err(ProviderConfigurationError::InvalidApiVersion {
                        provider: record.name.clone(),
                    });
                }
                None => None,
            };
            let configuration = OpenAiProviderConfiguration::new(
                record.base_url.clone(),
                api_version,
                api_key,
                timeout,
            );

            Ok(Arc::new(OpenAiProvider::new(configuration)))
        }
    }
}

#[async_trait]
impl ConfigurationLoader for ProviderConfigurationLoader {
    fn name(&self) -> &'static str {
        "providers"
    }

    async fn load(&self) -> Result<(), ConfigurationLoaderError> {
        let records = self.source.load_provider_configurations().await?;
        let providers = records
            .iter()
            .filter(|record| record.enabled)
            .map(|record| Ok((record.id, build_provider(record)?)))
            .collect::<Result<ProviderSnapshot, ProviderConfigurationError>>()?;

        self.publisher.publish(providers);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
