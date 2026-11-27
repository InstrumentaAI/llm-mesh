use std::{
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use async_trait::async_trait;
use uuid::Uuid;

use super::ds::{DefaultRateLimitService, RateLimitError, RateLimitPolicy};
use super::utils::{RateLimitPolicyProvider, RateLimitService};
use crate::stores::{Admission, RateLimitCounter, RateLimitStore};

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

/// Accepts every request. For tests and fixtures that do not exercise rate limiting.
pub struct NoRateLimits;

#[async_trait]
impl RateLimitService for NoRateLimits {
    async fn check(&self, _client_id: Uuid) -> Result<(), RateLimitError> {
        Ok(())
    }
}

/// Returns a rate-limit service that accepts every request.
pub fn no_rate_limits() -> Arc<dyn RateLimitService> {
    Arc::new(NoRateLimits)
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
