use std::{error::Error as StdError, time::SystemTime};

use async_trait::async_trait;
use bigdecimal::BigDecimal;
use serde_json::Value;
use thiserror::Error;
use uuid::Uuid;

/// Client authentication data retrieved from durable storage.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredClientAuthenticationRecord {
    pub id: Uuid,
    pub name: String,
    pub client_type: String,
    pub status: String,
    pub client_api_key_hash: Vec<u8>,
    pub expires_at: Option<SystemTime>,
    pub revoked_at: Option<SystemTime>,
}

/// Complete provider configuration retrieved from durable storage.
#[derive(Clone, Debug, PartialEq)]
pub struct StoredProviderRecord {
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
    pub created_at: SystemTime,
    pub updated_at: SystemTime,
}

/// Complete model configuration retrieved from durable storage.
#[derive(Clone, Debug, PartialEq)]
pub struct StoredModelRecord {
    pub id: Uuid,
    pub provider_id: Uuid,
    pub name: String,
    pub display_name: Option<String>,
    pub model_type: String,
    pub enabled: bool,
    pub supports_streaming: bool,
    pub supports_tools: bool,
    pub supports_vision: bool,
    pub context_window_tokens: Option<i32>,
    pub max_output_tokens: Option<i32>,
    pub input_token_price: Option<BigDecimal>,
    pub cache_read_input_token_price: Option<BigDecimal>,
    pub cache_write_input_token_price: Option<BigDecimal>,
    pub output_token_price: Option<BigDecimal>,
    pub price_per_tokens: i32,
    pub currency: String,
    pub settings: Value,
    pub created_at: SystemTime,
    pub updated_at: SystemTime,
}

/// Complete provider and model configuration loaded in one worker cycle.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StoredModelConfiguration {
    pub providers: Vec<StoredProviderRecord>,
    pub models: Vec<StoredModelRecord>,
}

/// Backend-independent failures returned by durable configuration storage.
#[derive(Debug, Error)]
pub enum ConfigurationStoreError {
    #[error("configuration store is unavailable")]
    Unavailable {
        #[source]
        source: Box<dyn StdError + Send + Sync>,
    },
    #[error("configuration store operation '{operation}' timed out")]
    Timeout {
        operation: &'static str,
        #[source]
        source: Box<dyn StdError + Send + Sync>,
    },
    #[error("configuration store query '{operation}' failed")]
    QueryFailed {
        operation: &'static str,
        #[source]
        source: Box<dyn StdError + Send + Sync>,
    },
    #[error("configuration store returned invalid data for '{operation}'")]
    InvalidData {
        operation: &'static str,
        #[source]
        source: Box<dyn StdError + Send + Sync>,
    },
}

impl ConfigurationStoreError {
    /// Classifies a failure to connect to or reach durable configuration storage.
    pub fn unavailable(source: impl StdError + Send + Sync + 'static) -> Self {
        Self::Unavailable {
            source: Box::new(source),
        }
    }

    /// Classifies a store operation that exceeded its deadline.
    pub fn timeout(operation: &'static str, source: impl StdError + Send + Sync + 'static) -> Self {
        Self::Timeout {
            operation,
            source: Box::new(source),
        }
    }

    /// Classifies a query failure against an available store.
    pub fn query_failed(
        operation: &'static str,
        source: impl StdError + Send + Sync + 'static,
    ) -> Self {
        Self::QueryFailed {
            operation,
            source: Box::new(source),
        }
    }

    /// Classifies stored data that cannot be represented by store-owned records.
    pub fn invalid_data(
        operation: &'static str,
        source: impl StdError + Send + Sync + 'static,
    ) -> Self {
        Self::InvalidData {
            operation,
            source: Box::new(source),
        }
    }
}

/// Retrieves the durable records used to build runtime configuration snapshots.
///
/// Implementations own backend-specific concerns such as connection pools, queries, and row
/// decoding. Configuration sources consume this interface without depending on PostgreSQL or a
/// particular database client.
#[async_trait]
pub trait ConfigurationStore: Send + Sync {
    async fn list_clients(
        &self,
    ) -> Result<Vec<StoredClientAuthenticationRecord>, ConfigurationStoreError>;

    async fn load_model_configuration(
        &self,
    ) -> Result<StoredModelConfiguration, ConfigurationStoreError>;
}
