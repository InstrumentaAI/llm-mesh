use std::time::Duration;

use thiserror::Error;

use crate::services::{
    ClientIdentitySnapshotError, ModelCatalogSnapshotError, ModelRoutingSnapshotError,
};

/**
Failure returned by a client authentication configuration source.

The source implementation supplies a safe diagnostic message. It must not include API keys or
stored API-key hashes.
*/
#[derive(Debug, Error, Eq, PartialEq)]
#[error("failed to load client authentication configuration: {message}")]
pub struct ClientAuthenticationSourceError {
    message: String,
}

/**
Creates source errors without exposing the internal field used for display formatting.

PostgreSQL and test source implementations use this constructor to report load failures through a
common boundary.
*/
impl ClientAuthenticationSourceError {
    /**
    Creates a source error from a safe diagnostic message.

    Callers are responsible for excluding credentials and credential hashes from the message.
    */
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

/// Failure returned by a model-routing configuration source.
#[derive(Debug, Error, Eq, PartialEq)]
#[error("failed to load model-routing configuration: {message}")]
pub struct ModelRoutingSourceError {
    message: String,
}

impl ModelRoutingSourceError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

/// Failure returned by a model-catalog configuration source.
#[derive(Debug, Error, Eq, PartialEq)]
#[error("failed to load model-catalog configuration: {message}")]
pub struct ModelCatalogSourceError {
    message: String,
}

impl ModelCatalogSourceError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

/** Failures produced while loading one configuration domain. */
#[derive(Debug, Error)]
pub enum ConfigurationLoaderError {
    #[error(transparent)]
    Source(#[from] ClientAuthenticationSourceError),
    #[error("loaded client authentication configuration is invalid: {0}")]
    InvalidSnapshot(#[from] ClientIdentitySnapshotError),
    #[error(transparent)]
    RoutingSource(#[from] ModelRoutingSourceError),
    #[error("loaded model-routing configuration is invalid: {0}")]
    InvalidRoutingSnapshot(#[from] ModelRoutingSnapshotError),
    #[error(transparent)]
    ModelCatalogSource(#[from] ModelCatalogSourceError),
    #[error("loaded model-catalog configuration is invalid: {0}")]
    InvalidModelCatalogSnapshot(#[from] ModelCatalogSnapshotError),
}

/** Failures produced while constructing or initially loading the configuration manager. */
#[derive(Debug, Error)]
pub enum ConfigurationManagerError {
    #[error("configuration loader '{name}' failed: {source}")]
    Loader {
        name: &'static str,
        #[source]
        source: ConfigurationLoaderError,
    },
    #[error("configuration reload interval must be greater than zero, received {0:?}")]
    InvalidReloadInterval(Duration),
}
