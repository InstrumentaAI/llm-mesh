use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, atomic::Ordering},
};

use arc_swap::ArcSwap;
use async_trait::async_trait;
use uuid::Uuid;

use super::ds::{
    InMemoryRateLimitPolicyProvider, RateLimitError, RateLimitPolicy, RateLimitPolicySnapshot,
    RateLimitPolicySnapshotError, RawRateLimitPolicySnapshot,
};

/// Supplies the current immutable rate-limit policies to the request path.
pub trait RateLimitPolicyProvider: Send + Sync {
    fn current_policies(&self) -> Arc<RateLimitPolicySnapshot>;
}

/**
Admits a request against every rate-limit policy that applies to its client.

This replaces the `validate_rate_limit` placeholder on `UsageLimitService`. The plan is still to
run the budget pre-check and this check in one Redis call, once the budget usage key shares the
client's `{client:<uuid>}` hash tag.
*/
#[async_trait]
pub trait RateLimitService: Send + Sync {
    /// Counts the request if its client is under every policy; otherwise returns `Exceeded`.
    async fn check(&self, client_id: Uuid) -> Result<(), RateLimitError>;
}

/// Publishes a complete validated rate-limit policy snapshot.
pub trait RateLimitPolicySnapshotPublisher: Send + Sync {
    fn publish(&self, snapshot: RateLimitPolicySnapshot);
}

impl RateLimitPolicySnapshot {
    /// Returns the client's policies, or an empty slice when the client has none.
    pub fn policies_for_client(&self, client_id: Uuid) -> &[RateLimitPolicy] {
        self.policies_by_client
            .get(&client_id)
            .map_or(&[], Vec::as_slice)
    }
}

impl InMemoryRateLimitPolicyProvider {
    pub fn new(snapshot: RateLimitPolicySnapshot) -> Self {
        Self {
            current: ArcSwap::from_pointee(snapshot),
            has_published: false.into(),
        }
    }

    /// Returns whether a validated snapshot has been published at least once.
    pub fn is_ready(&self) -> bool {
        self.has_published.load(Ordering::Acquire)
    }

    /// Replaces the active snapshot while in-flight requests retain the old one.
    pub fn replace(&self, snapshot: RateLimitPolicySnapshot) {
        self.current.store(Arc::new(snapshot));
        self.has_published.store(true, Ordering::Release);
    }
}

impl RateLimitPolicyProvider for InMemoryRateLimitPolicyProvider {
    fn current_policies(&self) -> Arc<RateLimitPolicySnapshot> {
        self.current.load_full()
    }
}

impl RateLimitPolicySnapshotPublisher for InMemoryRateLimitPolicyProvider {
    fn publish(&self, snapshot: RateLimitPolicySnapshot) {
        self.replace(snapshot);
    }
}

/**
Validates raw policies and groups them by client.

The database enforces the same rules; checking again here keeps a snapshot from a source that
bypasses the constraints from being published.
*/
pub fn build_rate_limit_policy_snapshot(
    raw: RawRateLimitPolicySnapshot,
) -> Result<RateLimitPolicySnapshot, RateLimitPolicySnapshotError> {
    let mut seen_windows = HashSet::with_capacity(raw.policies.len());
    let mut policies_by_client: HashMap<Uuid, Vec<RateLimitPolicy>> = HashMap::new();

    for record in raw.policies {
        let Ok(limit) = u64::try_from(record.limit_value) else {
            return Err(RateLimitPolicySnapshotError::NonPositiveLimit {
                policy_id: record.id,
            });
        };
        if limit == 0 {
            return Err(RateLimitPolicySnapshotError::NonPositiveLimit {
                policy_id: record.id,
            });
        }

        let Ok(window_seconds) = u32::try_from(record.window_seconds) else {
            return Err(RateLimitPolicySnapshotError::NonPositiveWindow {
                policy_id: record.id,
            });
        };
        if window_seconds == 0 {
            return Err(RateLimitPolicySnapshotError::NonPositiveWindow {
                policy_id: record.id,
            });
        }

        if !seen_windows.insert((record.client_id, window_seconds)) {
            return Err(RateLimitPolicySnapshotError::DuplicateWindow {
                client_id: record.client_id,
                window_seconds,
            });
        }

        policies_by_client
            .entry(record.client_id)
            .or_default()
            .push(RateLimitPolicy {
                id: record.id,
                limit,
                window_seconds,
            });
    }

    Ok(RateLimitPolicySnapshot { policies_by_client })
}
