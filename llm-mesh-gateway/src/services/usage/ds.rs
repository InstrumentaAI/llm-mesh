use std::sync::Arc;

use thiserror::Error;

use crate::stores::UsageStore;

/// Failures produced while tracking request usage.
#[derive(Debug, Error)]
pub enum UsageError {
    #[error("usage tracking failed: {0}")]
    Tracking(String),
    #[error("usage store is unavailable: {0}")]
    Unavailable(String),
}

/// Coordinates usage accounting independently of its storage implementation.
pub struct DefaultUsageService {
    pub(super) store: Arc<dyn UsageStore>,
}
