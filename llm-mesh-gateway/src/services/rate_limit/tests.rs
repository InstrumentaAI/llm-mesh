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
