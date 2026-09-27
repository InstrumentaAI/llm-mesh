use thiserror::Error;

use super::ProviderName;

/// Provider-independent error categories used by the gateway.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProviderErrorKind {
    Authentication,
    InvalidRequest,
    RateLimit,
    Overloaded,
    ProviderUnavailable,
    Timeout,
    Unknown,
}

/// A normalized failure returned by a provider implementation.
#[derive(Debug, Error)]
#[error("{provider} provider request failed: {message}")]
pub struct ProviderError {
    pub kind: ProviderErrorKind,
    pub provider: ProviderName,
    pub status: Option<u16>,
    pub message: String,
}

impl ProviderError {
    pub fn new(
        kind: ProviderErrorKind,
        provider: ProviderName,
        status: Option<u16>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            provider,
            status,
            message: message.into(),
        }
    }
}
