use std::{error::Error as StdError, time::SystemTime};

use async_trait::async_trait;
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

/// Model-catalog entry retrieved from durable storage.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredModelCatalogRecord {
    pub model_id: Uuid,
    pub provider_name: String,
    pub model_name: String,
    pub provider_id: Uuid,
    pub provider_type: String,
    pub created_at: i64,
}

/// Client-to-model permission data retrieved from durable storage.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredModelPermissionRecord {
    pub client_id: Uuid,
    pub model_id: Uuid,
    pub effect: String,
}

/// Client token-quota policy retrieved from durable storage.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredBudgetPolicyRecord {
    pub id: Uuid,
    pub client_id: Uuid,
    pub limit_amount: i64,
    pub period_hours: i32,
    pub enabled: bool,
}

/// Enabled client-wide rate-limit policy retrieved from durable storage.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredRateLimitPolicyRecord {
    pub id: Uuid,
    pub client_id: Uuid,
    pub limit_value: i64,
    pub window_seconds: i32,
}

/// Enabled provider connection retrieved from durable storage.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredProviderConfigurationRecord {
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

    async fn load_model_catalog(
        &self,
    ) -> Result<Vec<StoredModelCatalogRecord>, ConfigurationStoreError>;

    async fn load_budget_policies(
        &self,
    ) -> Result<Vec<StoredBudgetPolicyRecord>, ConfigurationStoreError>;

    async fn load_model_permissions(
        &self,
    ) -> Result<Vec<StoredModelPermissionRecord>, ConfigurationStoreError>;

    async fn load_rate_limit_policies(
        &self,
    ) -> Result<Vec<StoredRateLimitPolicyRecord>, ConfigurationStoreError>;

    async fn load_provider_configurations(
        &self,
    ) -> Result<Vec<StoredProviderConfigurationRecord>, ConfigurationStoreError>;
}
