use async_trait::async_trait;

use super::UsageStoreError;

/// One counter the admission script checks and, if every counter is under its limit, increases.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RateLimitCounter {
    /// Redis key for one policy's current window.
    pub key: String,
    /// The counter is at its limit once it reaches this value.
    pub limit: u64,
    /// Unix time at which the window ends; set as the key's expiry when the key is created.
    pub expires_at: u64,
}

/// Result of one admission call.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Admission {
    /// Every counter was under its limit, and every counter was increased by one.
    Accepted,
    /// The counter at this index was at its limit, and of all such counters its window ends
    /// last. No counter changed.
    Rejected { index: usize },
}

/**
Atomic request admission against a group of counters.

All counters in one call must be in the same Redis Cluster slot, because the script that checks
them runs on one node. See §3.3 and §3.5 of the rate-limiting RFC.
*/
#[async_trait]
pub trait RateLimitStore: Send + Sync {
    /// Checks every counter, then increases all of them only if none is at its limit.
    async fn admit(&self, counters: &[RateLimitCounter]) -> Result<Admission, UsageStoreError>;
}
