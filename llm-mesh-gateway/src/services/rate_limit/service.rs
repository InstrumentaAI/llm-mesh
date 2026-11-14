use std::{
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use async_trait::async_trait;
use thiserror::Error;
use uuid::Uuid;

use super::{RateLimitPolicy, RateLimitPolicyProvider};
use crate::stores::{Admission, RateLimitCounter, RateLimitStore};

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

/// Admits a request against every rate-limit policy that applies to its client.
#[async_trait]
pub trait RateLimitService: Send + Sync {
    /// Counts the request if its client is under every policy; otherwise returns `Exceeded`.
    async fn check(&self, client_id: Uuid) -> Result<(), RateLimitError>;
}

/// Rate-limit service over an in-memory policy snapshot and a shared counter store.
pub struct DefaultRateLimitService {
    policies: Arc<dyn RateLimitPolicyProvider>,
    store: Arc<dyn RateLimitStore>,
}

impl DefaultRateLimitService {
    pub fn new(policies: Arc<dyn RateLimitPolicyProvider>, store: Arc<dyn RateLimitStore>) -> Self {
        Self { policies, store }
    }
}

#[async_trait]
impl RateLimitService for DefaultRateLimitService {
    async fn check(&self, client_id: Uuid) -> Result<(), RateLimitError> {
        let snapshot = self.policies.current_policies();
        let policies = snapshot.policies_for_client(client_id);
        if policies.is_empty() {
            return Ok(());
        }

        let now = unix_timestamp()?;
        let counters: Vec<RateLimitCounter> = policies
            .iter()
            .map(|policy| counter(client_id, policy, now))
            .collect();

        match self.store.admit(&counters).await {
            Ok(Admission::Accepted) => Ok(()),
            Ok(Admission::Rejected { index }) => Err(RateLimitError::Exceeded {
                retry_after_seconds: counters[index].expires_at.saturating_sub(now).max(1),
            }),
            Err(error) => Err(RateLimitError::Unavailable(error.to_string())),
        }
    }
}

/**
Builds the counter for one policy's current fixed window (§3.2 and §3.3 of the RFC).

Time is cut into blocks of `window_seconds`. Block number `window_id` is part of the key, so a
new block uses a new key, and the key expires when the block ends.
*/
pub(super) fn counter(client_id: Uuid, policy: &RateLimitPolicy, now: u64) -> RateLimitCounter {
    let window_seconds = u64::from(policy.window_seconds);
    let window_id = now / window_seconds;

    RateLimitCounter {
        key: format!(
            "llm-mesh:rate-limit:{{client:{client_id}}}:{}:{window_id}",
            policy.id
        ),
        limit: policy.limit,
        expires_at: (window_id + 1) * window_seconds,
    }
}

fn unix_timestamp() -> Result<u64, RateLimitError> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .map_err(|error| RateLimitError::Tracking(error.to_string()))
}
