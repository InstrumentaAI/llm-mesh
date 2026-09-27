use std::{error::Error as StdError, time::SystemTime};

use async_trait::async_trait;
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
    Query {
        operation: &'static str,
        #[source]
        source: Box<dyn StdError + Send + Sync>,
    },
    #[error("configuration store result for '{operation}' could not be decoded")]
    Decode {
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
    pub fn query(operation: &'static str, source: impl StdError + Send + Sync + 'static) -> Self {
        Self::Query {
            operation,
            source: Box::new(source),
        }
    }

    /// Classifies a failure to decode stored data into store-owned records.
    pub fn decode(operation: &'static str, source: impl StdError + Send + Sync + 'static) -> Self {
        Self::Decode {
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
}
