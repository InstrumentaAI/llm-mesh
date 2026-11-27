//! Runs the admission script against a real Redis Cluster.
//!
//! Needs `REDIS_CLUSTER_NODES` (for the local cluster: `redis://127.0.0.1:7002`), so the test
//! is ignored by default: `REDIS_CLUSTER_NODES=redis://127.0.0.1:7002 cargo test -- --ignored`.

use std::time::{SystemTime, UNIX_EPOCH};

use llm_mesh_gateway::stores::{Admission, RateLimitCounter, RateLimitStore, RedisUsageStore};

/// Builds counters for one client's window, named by the current time so runs never collide.
fn counters(limits: &[u64]) -> Vec<RateLimitCounter> {
    let windows = vec![60; limits.len()];
    counters_with_windows(limits, &windows)
}

/// Like `counters`, with each counter's window ending the given number of seconds from now.
fn counters_with_windows(limits: &[u64], windows: &[u64]) -> Vec<RateLimitCounter> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let client = now.as_nanos();
    limits
        .iter()
        .zip(windows)
        .enumerate()
        .map(|(index, (limit, window))| RateLimitCounter {
            key: format!("llm-mesh:rate-limit:{{client:{client}}}:{index}:test"),
            limit: *limit,
            expires_at: now.as_secs() + window,
        })
        .collect()
}

#[tokio::test]
#[ignore = "needs REDIS_CLUSTER_NODES"]
async fn accepts_until_the_lowest_limit_and_leaves_counters_unchanged_on_rejection() {
    let store = RedisUsageStore::new().await.unwrap();
    // P1 allows 2, P2 allows 5: the third request must be rejected by P1 (index 0).
    let counters = counters(&[2, 5]);

    assert_eq!(store.admit(&counters).await.unwrap(), Admission::Accepted);
    assert_eq!(store.admit(&counters).await.unwrap(), Admission::Accepted);
    assert_eq!(
        store.admit(&counters).await.unwrap(),
        Admission::Rejected { index: 0 }
    );
    // Still rejected, so the rejected attempt did not increase any counter past the limit.
    assert_eq!(
        store.admit(&counters).await.unwrap(),
        Admission::Rejected { index: 0 }
    );
}

#[tokio::test]
#[ignore = "needs REDIS_CLUSTER_NODES"]
async fn accepts_with_no_counters() {
    let store = RedisUsageStore::new().await.unwrap();

    assert_eq!(store.admit(&[]).await.unwrap(), Admission::Accepted);
}

#[tokio::test]
#[ignore = "needs REDIS_CLUSTER_NODES"]
async fn rejection_names_the_full_counter_whose_window_ends_last() {
    let store = RedisUsageStore::new().await.unwrap();
    // P1 (short window) and P2 (long window) both allow 1, so the second request fills both.
    // The request cannot pass before P2's window ends, so P2 (index 1) is reported.
    let counters = counters_with_windows(&[1, 1], &[60, 3_600]);

    assert_eq!(store.admit(&counters).await.unwrap(), Admission::Accepted);
    assert_eq!(
        store.admit(&counters).await.unwrap(),
        Admission::Rejected { index: 1 }
    );
}
