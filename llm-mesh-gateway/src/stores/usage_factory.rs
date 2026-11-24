use std::{env, str::FromStr, sync::Arc};

use redis::RedisError;
use thiserror::Error;
use tracing::info;

use super::{RateLimitStore, RedisUsageStore, UsageStore};

const USAGE_STORE_TYPE_ENV: &str = "USAGE_STORE_TYPE";
const DEFAULT_USAGE_STORE_TYPE: &str = "redis";

/// Errors produced while selecting or constructing a usage store.
#[derive(Debug, Error)]
pub enum UsageStoreBuildError {
    #[error("unsupported usage store type: {0}")]
    UnsupportedStoreType(String),
    #[error("failed to create Redis usage store: {0}")]
    Redis(#[from] RedisError),
}

/// NoSQL store implementations available for usage data.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UsageStoreType {
    Redis,
}

impl UsageStoreType {
    /// Loads and validates the configured usage store type.
    pub fn from_env() -> Result<Self, UsageStoreBuildError> {
        let configured_type =
            env::var(USAGE_STORE_TYPE_ENV).unwrap_or_else(|_| DEFAULT_USAGE_STORE_TYPE.to_owned());

        configured_type.parse()
    }

    /// Returns the configuration name for this store type.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Redis => "redis",
        }
    }
}

impl FromStr for UsageStoreType {
    type Err = UsageStoreBuildError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "redis" => Ok(Self::Redis),
            _ => Err(UsageStoreBuildError::UnsupportedStoreType(value.to_owned())),
        }
    }
}

/// The two views of the one shared runtime store: token usage and rate-limit counters.
pub struct RuntimeStores {
    pub usage: Arc<dyn UsageStore>,
    pub rate_limit: Arc<dyn RateLimitStore>,
}

/// Constructs the configured runtime store once and returns both of its views.
pub async fn default_runtime_stores() -> Result<RuntimeStores, UsageStoreBuildError> {
    let store_type = UsageStoreType::from_env()?;
    info!(store_type = store_type.as_str(), "selected usage store");

    match store_type {
        UsageStoreType::Redis => {
            let store = Arc::new(RedisUsageStore::new().await?);
            Ok(RuntimeStores {
                usage: Arc::clone(&store) as Arc<dyn UsageStore>,
                rate_limit: store,
            })
        }
    }
}

/// Selects and constructs the usage store configured for this deployment.
#[allow(clippy::question_mark)] // Keep error propagation explicit in the store factory.
pub async fn default_usage_store() -> Result<Arc<dyn UsageStore>, UsageStoreBuildError> {
    let store_type = match UsageStoreType::from_env() {
        Ok(store_type) => store_type,
        Err(error) => return Err(error),
    };
    info!(store_type = store_type.as_str(), "selected usage store");

    build_usage_store(store_type).await
}

/// Constructs the selected usage store implementation.
pub async fn build_usage_store(
    store_type: UsageStoreType,
) -> Result<Arc<dyn UsageStore>, UsageStoreBuildError> {
    match store_type {
        UsageStoreType::Redis => match RedisUsageStore::new().await {
            Ok(store) => Ok(Arc::new(store)),
            Err(error) => Err(UsageStoreBuildError::Redis(error)),
        },
    }
}
