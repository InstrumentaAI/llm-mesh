use std::{
    env,
    time::{Duration, SystemTime},
};

use async_trait::async_trait;
use serde_json::Value;
use sqlx::{PgPool, postgres::PgPoolOptions};
use thiserror::Error;
use time::OffsetDateTime;
use uuid::Uuid;

use super::{
    ConfigurationStore, ConfigurationStoreError, StoredBudgetPolicyRecord,
    StoredClientAuthenticationRecord, StoredModelCatalogRecord, StoredModelPermissionRecord,
    StoredProviderConfigurationRecord, StoredRateLimitPolicyRecord,
};

const DATABASE_URL_ENV: &str = "DATABASE_URL";
const POSTGRES_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const CONNECT_OPERATION: &str = "connect";
const LIST_CLIENTS_OPERATION: &str = "list_clients";
const LOAD_MODEL_CATALOG_OPERATION: &str = "load_model_catalog";
const LOAD_BUDGET_POLICIES_OPERATION: &str = "load_budget_policies";
const LOAD_MODEL_PERMISSIONS_OPERATION: &str = "load_model_permissions";
const LOAD_RATE_LIMIT_POLICIES_OPERATION: &str = "load_rate_limit_policies";
const LOAD_PROVIDER_CONFIGURATIONS_OPERATION: &str = "load_provider_configurations";

const LIST_CLIENTS_QUERY: &str = r#"
    SELECT
        id,
        name,
        client_type,
        status,
        client_api_key_hash,
        expires_at,
        revoked_at
    FROM clients
    ORDER BY id
"#;

const LOAD_MODEL_CATALOG_QUERY: &str = r#"
    SELECT
        m.id AS model_id,
        p.name AS provider_name,
        m.name AS model_name,
        p.id AS provider_id,
        p.provider_type,
        m.created_at
    FROM models AS m
    JOIN providers AS p ON p.id = m.provider_id
    WHERE m.enabled AND p.enabled
    ORDER BY p.name, m.name
"#;

const LOAD_BUDGET_POLICIES_QUERY: &str = r#"
    SELECT
        id,
        client_id,
        limit_amount,
        period_hours,
        enabled
    FROM budget_policies
    ORDER BY client_id
"#;

const LOAD_MODEL_PERMISSIONS_QUERY: &str = r#"
    SELECT
        client_id,
        model_id,
        effect
    FROM client_model_permissions
    ORDER BY client_id, model_id
"#;

// Phase 1 of the rate-limiting RFC loads only client-wide policies: a client and no model.
const LOAD_RATE_LIMIT_POLICIES_QUERY: &str = r#"
    SELECT
        id,
        client_id,
        limit_value,
        window_seconds
    FROM rate_limit_policies
    WHERE enabled AND client_id IS NOT NULL AND model_id IS NULL
    ORDER BY client_id, window_seconds
"#;

const LOAD_PROVIDER_CONFIGURATIONS_QUERY: &str = r#"
    SELECT
        id,
        name,
        provider_type,
        base_url,
        credential_reference,
        region,
        enabled,
        timeout_ms,
        max_retries,
        settings::TEXT
    FROM providers
    ORDER BY name
"#;

type ClientRow = (
    Uuid,
    String,
    String,
    String,
    Vec<u8>,
    Option<OffsetDateTime>,
    Option<OffsetDateTime>,
);

type ProviderConfigurationRow = (
    Uuid,
    String,
    String,
    Option<String>,
    String,
    Option<String>,
    bool,
    Option<i32>,
    i32,
    String,
);

/// PostgreSQL implementation of the durable configuration-store boundary.
pub struct PostgresConfigurationStore {
    pool: PgPool,
}

/// Failures encountered while constructing a PostgreSQL configuration store.
#[derive(Debug, Error)]
pub enum PostgresConfigurationStoreBuildError {
    #[error("failed to load PostgreSQL database URL: {0}")]
    DatabaseUrl(#[from] env::VarError),
    #[error("failed to initialize PostgreSQL configuration store: {0}")]
    Store(#[from] ConfigurationStoreError),
}

impl PostgresConfigurationStore {
    /// Creates a store over an existing PostgreSQL pool.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Connects a new PostgreSQL pool and creates a configuration store over it.
    pub async fn connect(database_url: &str) -> Result<Self, ConfigurationStoreError> {
        let pool = PgPoolOptions::new()
            .acquire_timeout(POSTGRES_CONNECT_TIMEOUT)
            .connect(database_url)
            .await
            .map_err(Self::map_connection_error)?;
        Ok(Self::new(pool))
    }

    /// Creates a store without connecting until its first query.
    pub fn connect_lazy(database_url: &str) -> Result<Self, ConfigurationStoreError> {
        let pool = PgPoolOptions::new()
            .connect_lazy(database_url)
            .map_err(Self::map_connection_error)?;
        Ok(Self::new(pool))
    }

    /// Creates a lazy PostgreSQL store from this implementation's environment configuration.
    pub fn from_env() -> Result<Self, PostgresConfigurationStoreBuildError> {
        let database_url = env::var(DATABASE_URL_ENV)?;
        Ok(Self::connect_lazy(&database_url)?)
    }

    fn map_connection_error(error: sqlx::Error) -> ConfigurationStoreError {
        match error {
            error @ sqlx::Error::PoolTimedOut => {
                ConfigurationStoreError::timeout(CONNECT_OPERATION, error)
            }
            error => ConfigurationStoreError::unavailable(error),
        }
    }

    fn map_query_error(operation: &'static str, error: sqlx::Error) -> ConfigurationStoreError {
        match error {
            error @ sqlx::Error::PoolTimedOut => ConfigurationStoreError::timeout(operation, error),
            error @ (sqlx::Error::Io(_)
            | sqlx::Error::Tls(_)
            | sqlx::Error::PoolClosed
            | sqlx::Error::WorkerCrashed) => ConfigurationStoreError::unavailable(error),
            error @ (sqlx::Error::ColumnIndexOutOfBounds { .. }
            | sqlx::Error::ColumnNotFound(_)
            | sqlx::Error::ColumnDecode { .. }
            | sqlx::Error::Decode(_)
            | sqlx::Error::TypeNotFound { .. }) => {
                ConfigurationStoreError::invalid_data(operation, error)
            }
            error => ConfigurationStoreError::query_failed(operation, error),
        }
    }
}

#[async_trait]
impl ConfigurationStore for PostgresConfigurationStore {
    async fn list_clients(
        &self,
    ) -> Result<Vec<StoredClientAuthenticationRecord>, ConfigurationStoreError> {
        let rows = sqlx::query_as::<_, ClientRow>(LIST_CLIENTS_QUERY)
            .fetch_all(&self.pool)
            .await
            .map_err(|error| Self::map_query_error(LIST_CLIENTS_OPERATION, error))?;

        Ok(rows
            .into_iter()
            .map(
                |(id, name, client_type, status, client_api_key_hash, expires_at, revoked_at)| {
                    StoredClientAuthenticationRecord {
                        id,
                        name,
                        client_type,
                        status,
                        client_api_key_hash,
                        expires_at: expires_at.map(SystemTime::from),
                        revoked_at: revoked_at.map(SystemTime::from),
                    }
                },
            )
            .collect())
    }

    async fn load_model_catalog(
        &self,
    ) -> Result<Vec<StoredModelCatalogRecord>, ConfigurationStoreError> {
        let rows = sqlx::query_as::<_, (Uuid, String, String, Uuid, String, OffsetDateTime)>(
            LOAD_MODEL_CATALOG_QUERY,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|error| Self::map_query_error(LOAD_MODEL_CATALOG_OPERATION, error))?;

        Ok(rows
            .into_iter()
            .map(
                |(model_id, provider_name, model_name, provider_id, provider_type, created_at)| {
                    StoredModelCatalogRecord {
                        model_id,
                        provider_name,
                        model_name,
                        provider_id,
                        provider_type,
                        created_at: created_at.unix_timestamp(),
                    }
                },
            )
            .collect())
    }

    async fn load_budget_policies(
        &self,
    ) -> Result<Vec<StoredBudgetPolicyRecord>, ConfigurationStoreError> {
        let rows = sqlx::query_as::<_, (Uuid, Uuid, i64, i32, bool)>(LOAD_BUDGET_POLICIES_QUERY)
            .fetch_all(&self.pool)
            .await
            .map_err(|error| Self::map_query_error(LOAD_BUDGET_POLICIES_OPERATION, error))?;

        Ok(rows
            .into_iter()
            .map(
                |(id, client_id, limit_amount, period_hours, enabled)| StoredBudgetPolicyRecord {
                    id,
                    client_id,
                    limit_amount,
                    period_hours,
                    enabled,
                },
            )
            .collect())
    }

    async fn load_model_permissions(
        &self,
    ) -> Result<Vec<StoredModelPermissionRecord>, ConfigurationStoreError> {
        let rows = sqlx::query_as::<_, (Uuid, Uuid, String)>(LOAD_MODEL_PERMISSIONS_QUERY)
            .fetch_all(&self.pool)
            .await
            .map_err(|error| Self::map_query_error(LOAD_MODEL_PERMISSIONS_OPERATION, error))?;

        Ok(rows
            .into_iter()
            .map(
                |(client_id, model_id, effect)| StoredModelPermissionRecord {
                    client_id,
                    model_id,
                    effect,
                },
            )
            .collect())
    }

    async fn load_rate_limit_policies(
        &self,
    ) -> Result<Vec<StoredRateLimitPolicyRecord>, ConfigurationStoreError> {
        let rows = sqlx::query_as::<_, (Uuid, Uuid, i64, i32)>(LOAD_RATE_LIMIT_POLICIES_QUERY)
            .fetch_all(&self.pool)
            .await
            .map_err(|error| Self::map_query_error(LOAD_RATE_LIMIT_POLICIES_OPERATION, error))?;

        Ok(rows
            .into_iter()
            .map(
                |(id, client_id, limit_value, window_seconds)| StoredRateLimitPolicyRecord {
                    id,
                    client_id,
                    limit_value,
                    window_seconds,
                },
            )
            .collect())
    }

    async fn load_provider_configurations(
        &self,
    ) -> Result<Vec<StoredProviderConfigurationRecord>, ConfigurationStoreError> {
        let rows =
            sqlx::query_as::<_, ProviderConfigurationRow>(LOAD_PROVIDER_CONFIGURATIONS_QUERY)
                .fetch_all(&self.pool)
                .await
                .map_err(|error| {
                    Self::map_query_error(LOAD_PROVIDER_CONFIGURATIONS_OPERATION, error)
                })?;

        rows.into_iter()
            .map(
                |(
                    id,
                    name,
                    provider_type,
                    base_url,
                    credential_reference,
                    region,
                    enabled,
                    timeout_ms,
                    max_retries,
                    settings,
                )| {
                    let settings = serde_json::from_str::<Value>(&settings).map_err(|error| {
                        ConfigurationStoreError::invalid_data(
                            LOAD_PROVIDER_CONFIGURATIONS_OPERATION,
                            error,
                        )
                    })?;

                    Ok(StoredProviderConfigurationRecord {
                        id,
                        name,
                        provider_type,
                        base_url,
                        credential_reference,
                        region,
                        enabled,
                        timeout_ms,
                        max_retries,
                        settings,
                    })
                },
            )
            .collect()
    }
}
