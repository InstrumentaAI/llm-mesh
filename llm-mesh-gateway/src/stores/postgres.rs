use std::{
    env,
    time::{Duration, SystemTime},
};

use async_trait::async_trait;
use bigdecimal::BigDecimal;
use serde_json::Value;
use sqlx::{PgPool, Row, postgres::PgPoolOptions, postgres::PgRow};
use thiserror::Error;
use time::OffsetDateTime;
use uuid::Uuid;

use super::{
    ConfigurationStore, ConfigurationStoreError, StoredClientAuthenticationRecord,
    StoredModelConfiguration, StoredModelRecord, StoredProviderRecord,
};

const DATABASE_URL_ENV: &str = "DATABASE_URL";
const POSTGRES_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const CONNECT_OPERATION: &str = "connect";
const LIST_CLIENTS_OPERATION: &str = "list_clients";
const LIST_PROVIDERS_OPERATION: &str = "list_providers";
const LIST_MODELS_OPERATION: &str = "list_models";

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

const LIST_PROVIDERS_QUERY: &str = r#"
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
        settings,
        created_at,
        updated_at
    FROM providers
    ORDER BY id
"#;

const LIST_MODELS_QUERY: &str = r#"
    SELECT
        id,
        provider_id,
        name,
        display_name,
        model_type,
        enabled,
        supports_streaming,
        supports_tools,
        supports_vision,
        context_window_tokens,
        max_output_tokens,
        input_token_price,
        cache_read_input_token_price,
        cache_write_input_token_price,
        output_token_price,
        price_per_tokens,
        currency,
        settings,
        created_at,
        updated_at
    FROM models
    ORDER BY id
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

    async fn list_providers(&self) -> Result<Vec<StoredProviderRecord>, ConfigurationStoreError> {
        let rows = sqlx::query(LIST_PROVIDERS_QUERY)
            .fetch_all(&self.pool)
            .await
            .map_err(|error| Self::map_query_error(LIST_PROVIDERS_OPERATION, error))?;

        rows.into_iter()
            .map(Self::provider_from_row)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| Self::map_query_error(LIST_PROVIDERS_OPERATION, error))
    }

    async fn list_models(&self) -> Result<Vec<StoredModelRecord>, ConfigurationStoreError> {
        let rows = sqlx::query(LIST_MODELS_QUERY)
            .fetch_all(&self.pool)
            .await
            .map_err(|error| Self::map_query_error(LIST_MODELS_OPERATION, error))?;

        rows.into_iter()
            .map(Self::model_from_row)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| Self::map_query_error(LIST_MODELS_OPERATION, error))
    }

    fn provider_from_row(row: PgRow) -> Result<StoredProviderRecord, sqlx::Error> {
        Ok(StoredProviderRecord {
            id: row.try_get("id")?,
            name: row.try_get("name")?,
            provider_type: row.try_get("provider_type")?,
            base_url: row.try_get("base_url")?,
            credential_reference: row.try_get("credential_reference")?,
            region: row.try_get("region")?,
            enabled: row.try_get("enabled")?,
            timeout_ms: row.try_get("timeout_ms")?,
            max_retries: row.try_get("max_retries")?,
            settings: row.try_get::<Value, _>("settings")?,
            created_at: SystemTime::from(row.try_get::<OffsetDateTime, _>("created_at")?),
            updated_at: SystemTime::from(row.try_get::<OffsetDateTime, _>("updated_at")?),
        })
    }

    fn model_from_row(row: PgRow) -> Result<StoredModelRecord, sqlx::Error> {
        Ok(StoredModelRecord {
            id: row.try_get("id")?,
            provider_id: row.try_get("provider_id")?,
            name: row.try_get("name")?,
            display_name: row.try_get("display_name")?,
            model_type: row.try_get("model_type")?,
            enabled: row.try_get("enabled")?,
            supports_streaming: row.try_get("supports_streaming")?,
            supports_tools: row.try_get("supports_tools")?,
            supports_vision: row.try_get("supports_vision")?,
            context_window_tokens: row.try_get("context_window_tokens")?,
            max_output_tokens: row.try_get("max_output_tokens")?,
            input_token_price: row.try_get::<Option<BigDecimal>, _>("input_token_price")?,
            cache_read_input_token_price: row
                .try_get::<Option<BigDecimal>, _>("cache_read_input_token_price")?,
            cache_write_input_token_price: row
                .try_get::<Option<BigDecimal>, _>("cache_write_input_token_price")?,
            output_token_price: row.try_get::<Option<BigDecimal>, _>("output_token_price")?,
            price_per_tokens: row.try_get("price_per_tokens")?,
            currency: row.try_get("currency")?,
            settings: row.try_get::<Value, _>("settings")?,
            created_at: SystemTime::from(row.try_get::<OffsetDateTime, _>("created_at")?),
            updated_at: SystemTime::from(row.try_get::<OffsetDateTime, _>("updated_at")?),
        })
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

    async fn load_model_configuration(
        &self,
    ) -> Result<StoredModelConfiguration, ConfigurationStoreError> {
        let providers = self.list_providers().await?;
        let models = self.list_models().await?;

        Ok(StoredModelConfiguration { providers, models })
    }
}
