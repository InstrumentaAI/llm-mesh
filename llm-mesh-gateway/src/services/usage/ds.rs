use std::sync::Arc;

use thiserror::Error;

use crate::stores::UsageStore;

/// Validated policy details carried from the pre-call check to post-call accounting.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QuotaContext {
    pub policy_id: String,
    pub period_hours: u32,
}

/// Failures produced while tracking request usage.
#[derive(Debug, Error)]
pub enum UsageError {
    #[error("token quota exceeded: current usage is {current}, quota is {quota}")]
    QuotaExceeded { current: u64, quota: u64 },
    #[error("provider response did not include token usage")]
    MissingUsage,
    #[error("usage tracking failed: {0}")]
    Tracking(String),
    #[error("usage store is unavailable: {0}")]
    Unavailable(String),
}

/// Coordinates usage accounting independently of its storage implementation.
pub struct DefaultUsageService {
    pub(super) store: Arc<dyn UsageStore>,
}
