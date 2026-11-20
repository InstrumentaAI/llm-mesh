use std::{
    collections::HashMap,
    sync::{Arc, atomic::AtomicBool},
};

use arc_swap::ArcSwap;
use thiserror::Error;
use uuid::Uuid;

use super::utils::RateLimitPolicyProvider;
use crate::stores::RateLimitStore;

/// One validated client-wide limit: at most `limit` requests per `window_seconds`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RateLimitPolicy {
    pub id: Uuid,
    pub limit: u64,
    pub window_seconds: u32,
}

/**
Immutable rate-limit policies consumed by the request path, grouped by client.

A client with no entry has no rate limit. Phase 1 of the rate-limiting RFC loads only
client-wide policies, so every policy here applies to all of its client's requests.

```text
RateLimitPolicySnapshot {
    client1 -> [P1 { limit: 10, window_seconds: 1 }, P2 { limit: 1000, window_seconds: 3600 }],
}
```
*/
#[derive(Debug, Default)]
pub struct RateLimitPolicySnapshot {
    pub(super) policies_by_client: HashMap<Uuid, Vec<RateLimitPolicy>>,
}

/// Unvalidated rate-limit policy row loaded through a configuration source.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RawRateLimitPolicyRecord {
    pub id: Uuid,
    pub client_id: Uuid,
    pub limit_value: i64,
    pub window_seconds: i32,
}

/// Complete unvalidated rate-limit policy configuration loaded by one worker cycle.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RawRateLimitPolicySnapshot {
    pub policies: Vec<RawRateLimitPolicyRecord>,
}

/// Failures that prevent a candidate rate-limit policy snapshot from being published.
#[derive(Debug, Error, Eq, PartialEq)]
pub enum RateLimitPolicySnapshotError {
    #[error("rate-limit policy '{policy_id}' has a non-positive limit")]
    NonPositiveLimit { policy_id: Uuid },
    #[error("rate-limit policy '{policy_id}' has a non-positive window")]
    NonPositiveWindow { policy_id: Uuid },
    #[error("client '{client_id}' has more than one rate-limit policy for {window_seconds}s")]
    DuplicateWindow {
        client_id: Uuid,
        window_seconds: u32,
    },
}

/**
In-process snapshot provider shared by the configuration loader and the request path.

Reads and writes use `ArcSwap`, so a request holds the `Arc` it loaded even after a later
`replace()` publishes a new snapshot.
*/
pub struct InMemoryRateLimitPolicyProvider {
    pub(super) current: ArcSwap<RateLimitPolicySnapshot>,
    pub(super) has_published: AtomicBool,
}

/// Failures produced while admitting a request against its client's rate-limit policies.
#[derive(Debug, Error)]
pub enum RateLimitError {
    #[error("rate limit exceeded")]
    Exceeded {
        /// Whole seconds until the rejecting policy's window ends, at least 1.
        retry_after_seconds: u64,
    },
    #[error("rate limiting failed: {0}")]
    Tracking(String),
    #[error("rate-limit store unavailable: {0}")]
    Unavailable(String),
}

/// Rate-limit service over an in-memory policy snapshot and a shared counter store.
pub struct DefaultRateLimitService {
    pub(super) policies: Arc<dyn RateLimitPolicyProvider>,
    pub(super) store: Arc<dyn RateLimitStore>,
}
