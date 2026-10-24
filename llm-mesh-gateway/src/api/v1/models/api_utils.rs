use std::time::Duration;

use serde::{Deserialize, Serialize};

/// A request-specific timeout expressed in seconds.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Timeout {
    Integer(u64),
    Float(f64),
}

impl Timeout {
    /// Returns whether the timeout is a positive finite duration.
    pub(super) fn is_valid(&self) -> bool {
        match self {
            Self::Integer(seconds) => *seconds > 0,
            Self::Float(seconds) => seconds.is_finite() && *seconds > 0.0,
        }
    }

    /// Converts the request value into an HTTP client timeout.
    pub fn duration(&self) -> Duration {
        match self {
            Self::Integer(seconds) => Duration::from_secs(*seconds),
            Self::Float(seconds) => Duration::from_secs_f64(*seconds),
        }
    }
}
