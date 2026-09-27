use std::{error::Error as StdError, time::Duration};

use thiserror::Error;

use crate::services::{
    ClientIdentitySnapshotError, ModelCatalogSnapshotError, ModelRoutingSnapshotError,
};
use crate::stores::ConfigurationStoreError;

/**
Failure returned by any external configuration source.

The variants provide stable, backend-independent categories for retry policy and metrics. Their
display messages intentionally omit backend details, while `source()` retains the original error
chain for controlled diagnostics.
*/
#[derive(Debug, Error)]
pub enum ConfigurationSourceError {
    #[error("configuration source is unavailable")]
    Unavailable {
        #[source]
        source: Box<dyn StdError + Send + Sync>,
    },
    #[error("configuration source operation timed out")]
    Timeout {
        #[source]
        source: Box<dyn StdError + Send + Sync>,
    },
    #[error("configuration source query failed")]
    Query {
        #[source]
        source: Box<dyn StdError + Send + Sync>,
    },
    #[error("configuration source data could not be decoded")]
    Decode {
        #[source]
        source: Box<dyn StdError + Send + Sync>,
    },
}

impl ConfigurationSourceError {
    /// Classifies a failure to connect to or otherwise reach the configuration source.
    pub fn unavailable(source: impl StdError + Send + Sync + 'static) -> Self {
        Self::Unavailable {
            source: Box::new(source),
        }
    }

    /// Classifies a configuration source operation that exceeded its deadline.
    pub fn timeout(source: impl StdError + Send + Sync + 'static) -> Self {
        Self::Timeout {
            source: Box::new(source),
        }
    }

    /// Classifies a failure while querying an available configuration source.
    pub fn query(source: impl StdError + Send + Sync + 'static) -> Self {
        Self::Query {
            source: Box::new(source),
        }
    }

    /// Classifies a failure to decode source data into the raw configuration model.
    pub fn decode(source: impl StdError + Send + Sync + 'static) -> Self {
        Self::Decode {
            source: Box::new(source),
        }
    }
}

impl From<ConfigurationStoreError> for ConfigurationSourceError {
    fn from(error: ConfigurationStoreError) -> Self {
        match error {
            error @ ConfigurationStoreError::Unavailable { .. } => Self::unavailable(error),
            error @ ConfigurationStoreError::Timeout { .. } => Self::timeout(error),
            error @ ConfigurationStoreError::Query { .. } => Self::query(error),
            error @ ConfigurationStoreError::Decode { .. } => Self::decode(error),
        }
    }
}

/** Failures produced while loading one configuration domain. */
#[derive(Debug, Error)]
pub enum ConfigurationLoaderError {
    #[error(transparent)]
    Source(#[from] ConfigurationSourceError),
    #[error("loaded client authentication configuration is invalid: {0}")]
    InvalidSnapshot(#[from] ClientIdentitySnapshotError),
    #[error("loaded model-routing configuration is invalid: {0}")]
    InvalidRoutingSnapshot(#[from] ModelRoutingSnapshotError),
    #[error("loaded model-catalog configuration is invalid: {0}")]
    InvalidModelCatalogSnapshot(#[from] ModelCatalogSnapshotError),
}

/** Failures produced while constructing the configuration manager. */
#[derive(Debug, Error)]
pub enum ConfigurationManagerError {
    #[error("configuration reload interval must be greater than zero, received {0:?}")]
    InvalidReloadInterval(Duration),
}
