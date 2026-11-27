use uuid::Uuid;

use super::*;

const CLIENT1: Uuid = Uuid::from_u128(1);
const CLIENT2: Uuid = Uuid::from_u128(2);

fn record(
    id: u128,
    client_id: Uuid,
    limit_value: i64,
    window_seconds: i32,
) -> RawRateLimitPolicyRecord {
    RawRateLimitPolicyRecord {
        id: Uuid::from_u128(id),
        client_id,
        limit_value,
        window_seconds,
    }
}

fn build(
    records: Vec<RawRateLimitPolicyRecord>,
) -> Result<RateLimitPolicySnapshot, RateLimitPolicySnapshotError> {
    build_rate_limit_policy_snapshot(RawRateLimitPolicySnapshot { policies: records })
}

#[test]
fn groups_policies_by_client() {
    let snapshot = build(vec![
        record(10, CLIENT1, 10, 1),
        record(11, CLIENT1, 1_000, 3_600),
        record(20, CLIENT2, 5, 1),
    ])
    .unwrap();

    assert_eq!(
        snapshot.policies_for_client(CLIENT1),
        [
            RateLimitPolicy {
                id: Uuid::from_u128(10),
                limit: 10,
                window_seconds: 1,
            },
            RateLimitPolicy {
                id: Uuid::from_u128(11),
                limit: 1_000,
                window_seconds: 3_600,
            },
        ]
    );
    assert_eq!(snapshot.policies_for_client(CLIENT2).len(), 1);
}

#[test]
fn client_without_policies_has_none() {
    let snapshot = build(vec![record(10, CLIENT1, 10, 1)]).unwrap();

    assert!(snapshot.policies_for_client(CLIENT2).is_empty());
}

#[test]
fn rejects_non_positive_limit() {
    for limit_value in [0, -1] {
        assert_eq!(
            build(vec![record(10, CLIENT1, limit_value, 1)]).unwrap_err(),
            RateLimitPolicySnapshotError::NonPositiveLimit {
                policy_id: Uuid::from_u128(10),
            }
        );
    }
}

#[test]
fn rejects_non_positive_window() {
    for window_seconds in [0, -1] {
        assert_eq!(
            build(vec![record(10, CLIENT1, 10, window_seconds)]).unwrap_err(),
            RateLimitPolicySnapshotError::NonPositiveWindow {
                policy_id: Uuid::from_u128(10),
            }
        );
    }
}

#[test]
fn rejects_two_policies_for_one_client_and_window() {
    assert_eq!(
        build(vec![record(10, CLIENT1, 10, 1), record(11, CLIENT1, 20, 1)]).unwrap_err(),
        RateLimitPolicySnapshotError::DuplicateWindow {
            client_id: CLIENT1,
            window_seconds: 1,
        }
    );
}

#[test]
fn allows_the_same_window_for_different_clients() {
    assert!(build(vec![record(10, CLIENT1, 10, 1), record(20, CLIENT2, 10, 1)]).is_ok());
}

#[test]
fn provider_is_ready_only_after_first_publish() {
    let provider = InMemoryRateLimitPolicyProvider::new(RateLimitPolicySnapshot::default());
    assert!(!provider.is_ready());

    provider.publish(build(vec![record(10, CLIENT1, 10, 1)]).unwrap());

    assert!(provider.is_ready());
    assert_eq!(
        provider
            .current_policies()
            .policies_for_client(CLIENT1)
            .len(),
        1
    );
}

mod service {
    use std::sync::{Arc, Mutex};

    use async_trait::async_trait;
    use uuid::Uuid;

    use super::super::{service::counter, *};
    use crate::stores::{Admission, RateLimitCounter, RateLimitStore, UsageStoreError};

    const CLIENT1: Uuid = Uuid::from_u128(1);

    /// Returns a fixed admission and records the counters it was given.
    struct FakeStore {
        admission: Result<Admission, &'static str>,
        calls: Mutex<Vec<Vec<RateLimitCounter>>>,
    }

    impl FakeStore {
        fn returning(admission: Result<Admission, &'static str>) -> Arc<Self> {
            Arc::new(Self {
                admission,
                calls: Mutex::new(Vec::new()),
            })
        }

        fn calls(&self) -> Vec<Vec<RateLimitCounter>> {
            self.calls.lock().unwrap().clone()
        }
    }

    #[async_trait]
    impl RateLimitStore for FakeStore {
        async fn admit(&self, counters: &[RateLimitCounter]) -> Result<Admission, UsageStoreError> {
            self.calls.lock().unwrap().push(counters.to_vec());
            self.admission
                .map_err(|message| UsageStoreError::InvalidData {
                    operation: "admit",
                    message: message.to_owned(),
                })
        }
    }

    fn policy(id: u128, limit: u64, window_seconds: u32) -> RateLimitPolicy {
        RateLimitPolicy {
            id: Uuid::from_u128(id),
            limit,
            window_seconds,
        }
    }

    /// A service whose snapshot gives `CLIENT1` the given policies.
    fn service(policies: Vec<RateLimitPolicy>, store: Arc<FakeStore>) -> DefaultRateLimitService {
        let raw = RawRateLimitPolicySnapshot {
            policies: policies
                .iter()
                .map(|policy| RawRateLimitPolicyRecord {
                    id: policy.id,
                    client_id: CLIENT1,
                    limit_value: policy.limit as i64,
                    window_seconds: policy.window_seconds as i32,
                })
                .collect(),
        };
        let provider = InMemoryRateLimitPolicyProvider::new(RateLimitPolicySnapshot::default());
        provider.publish(build_rate_limit_policy_snapshot(raw).unwrap());
        DefaultRateLimitService::new(Arc::new(provider), store)
    }

    // §3.2 example: 3 requests per 10 seconds. Seconds 100–109 are window 10.
    #[test]
    fn counter_uses_the_fixed_window_in_its_key_and_expires_when_the_window_ends() {
        let policy = policy(0xa1, 3, 10);

        let at_101 = counter(CLIENT1, &policy, 101);
        assert_eq!(
            at_101.key,
            "llm-mesh:rate-limit:{client:00000000-0000-0000-0000-000000000001}:00000000-0000-0000-0000-0000000000a1:10"
        );
        assert_eq!(at_101.limit, 3);
        assert_eq!(at_101.expires_at, 110);

        let at_110 = counter(CLIENT1, &policy, 110);
        assert!(at_110.key.ends_with(":11"));
        assert_eq!(at_110.expires_at, 120);
    }

    #[tokio::test]
    async fn client_without_policies_makes_no_store_call() {
        let store = FakeStore::returning(Ok(Admission::Accepted));
        let service = service(Vec::new(), Arc::clone(&store));

        service.check(CLIENT1).await.unwrap();

        assert!(store.calls().is_empty());
    }

    // §2.1 example: P1 is 10 per second, P2 is 1,000 per hour. Both share the client's hash tag.
    #[tokio::test]
    async fn sends_one_counter_per_policy_in_the_clients_slot() {
        let store = FakeStore::returning(Ok(Admission::Accepted));
        let service = service(
            vec![policy(1, 10, 1), policy(2, 1_000, 3_600)],
            Arc::clone(&store),
        );

        service.check(CLIENT1).await.unwrap();

        let calls = store.calls();
        assert_eq!(calls.len(), 1);
        let keys: Vec<&str> = calls[0].iter().map(|c| c.key.as_str()).collect();
        assert_eq!(keys.len(), 2);
        for key in keys {
            assert!(
                key.starts_with(
                    "llm-mesh:rate-limit:{client:00000000-0000-0000-0000-000000000001}:"
                )
            );
        }
    }

    // §3.5 example: the 11th request within one second is rejected by P1, so retry after 1s.
    #[tokio::test]
    async fn rejection_reports_seconds_until_the_rejecting_window_ends() {
        let store = FakeStore::returning(Ok(Admission::Rejected { index: 0 }));
        let service = service(vec![policy(1, 10, 1), policy(2, 1_000, 3_600)], store);

        let error = service.check(CLIENT1).await.unwrap_err();

        assert!(matches!(
            error,
            RateLimitError::Exceeded {
                retry_after_seconds: 1
            }
        ));
    }

    // When P2 is the counter reported full, the wait runs to the end of P2's hour, not P1's second.
    #[tokio::test]
    async fn rejection_by_the_longer_window_reports_its_longer_wait() {
        let store = FakeStore::returning(Ok(Admission::Rejected { index: 1 }));
        let service = service(vec![policy(1, 10, 1), policy(2, 1_000, 3_600)], store);

        // Seconds left in the current hour, read before and after in case the clock ticks.
        let seconds_left = || 3_600 - unix_now() % 3_600;
        let before = seconds_left();
        let error = service.check(CLIENT1).await.unwrap_err();
        let after = seconds_left();

        let RateLimitError::Exceeded {
            retry_after_seconds,
        } = error
        else {
            panic!("expected Exceeded, got {error:?}");
        };
        assert!([before, after].contains(&retry_after_seconds));
    }

    fn unix_now() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
    }

    #[tokio::test]
    async fn store_failure_is_unavailable() {
        let store = FakeStore::returning(Err("redis down"));
        let service = service(vec![policy(1, 10, 1)], store);

        let error = service.check(CLIENT1).await.unwrap_err();

        assert!(matches!(error, RateLimitError::Unavailable(_)));
    }
}
