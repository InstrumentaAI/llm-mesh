use std::sync::Arc;

use thiserror::Error;

use crate::stores::UsageStore;

/// Validated policy details carried from the pre-call check to post-call accounting.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RequestLimitContext {
    pub policy_id: String,
    pub period_hours: u32,
}

/// Failures produced while admitting requests and tracking their usage.
#[derive(Debug, Error)]
pub enum RequestLimitError {
    #[error("token quota exceeded: current usage is {current}, quota is {quota}")]
    QuotaExceeded { current: u64, quota: u64 },
    #[error("rate limiting is not implemented")]
    RateLimitingNotImplemented,
    #[error("provider response did not include token usage")]
    MissingUsage,
    #[error("usage tracking failed: {0}")]
    Tracking(String),
    #[error("usage store is unavailable: {0}")]
    Unavailable(String),
}

/// Coordinates request admission and usage accounting independently of storage.
pub struct DefaultRequestLimitService {
    pub(super) store: Arc<dyn UsageStore>,
}
