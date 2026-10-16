use std::sync::{Arc, Mutex};

use async_trait::async_trait;

use super::*;
use crate::stores::{RuntimeBudgetPolicy, UsageStore, UsageStoreError};

#[derive(Default)]
struct RecordingUsageStore {
    policies: Mutex<Vec<RuntimeBudgetPolicy>>,
}

#[async_trait]
impl UsageStore for RecordingUsageStore {
    async fn get_budget_policy(
        &self,
        _client_id: &str,
    ) -> Result<Option<RuntimeBudgetPolicy>, UsageStoreError> {
        Ok(None)
    }

    async fn get_usage(&self, _key: &str) -> Result<u64, UsageStoreError> {
        Ok(0)
    }

    async fn increment_usage(
        &self,
        _key: &str,
        _amount: u64,
        _expires_at: u64,
    ) -> Result<u64, UsageStoreError> {
        Ok(0)
    }

    async fn reset_usage(&self, _key: &str) -> Result<(), UsageStoreError> {
        Ok(())
    }

    async fn set_usage(&self, _key: &str, _amount: u64) -> Result<(), UsageStoreError> {
        Ok(())
    }

    async fn delete_usage(&self, _key: &str) -> Result<(), UsageStoreError> {
        Ok(())
    }

    async fn replace_budget_policies(
        &self,
        policies: &[RuntimeBudgetPolicy],
    ) -> Result<(), UsageStoreError> {
        *self
            .policies
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = policies.to_vec();
        Ok(())
    }

    async fn ping(&self) -> Result<(), UsageStoreError> {
        Ok(())
    }
}

fn raw_policy(limit_amount: i64, enabled: bool) -> RawBudgetPolicyRecord {
    RawBudgetPolicyRecord {
        id: uuid::Uuid::from_u128(1),
        client_id: uuid::Uuid::from_u128(2),
        limit_amount,
        period_hours: 24,
        enabled,
    }
}

#[test]
fn builds_only_enabled_policies_and_maps_limit_amount_to_quota() {
    let snapshot = build_budget_policy_snapshot(RawBudgetPolicySnapshot {
        policies: vec![raw_policy(10_000, true), raw_policy(20_000, false)],
    })
    .unwrap();

    assert_eq!(snapshot.policies.len(), 1);
    assert_eq!(snapshot.policies[0].quota, 10_000);
}

#[test]
fn rejects_non_positive_quotas() {
    for quota in [-1, 0] {
        assert!(matches!(
            build_budget_policy_snapshot(RawBudgetPolicySnapshot {
                policies: vec![raw_policy(quota, true)],
            }),
            Err(BudgetPolicySnapshotError::NonPositiveQuota { .. })
        ));
    }
}

#[test]
fn rejects_non_positive_period_hours() {
    for period_hours in [-1, 0] {
        let mut policy = raw_policy(10_000, true);
        policy.period_hours = period_hours;

        assert!(matches!(
            build_budget_policy_snapshot(RawBudgetPolicySnapshot {
                policies: vec![policy],
            }),
            Err(BudgetPolicySnapshotError::NonPositivePeriodHours { .. })
        ));
    }
}

#[tokio::test]
async fn service_publishes_runtime_policies_and_becomes_ready() {
    let store = Arc::new(RecordingUsageStore::default());
    let service = BudgetPolicyService::new(store.clone());
    let snapshot = build_budget_policy_snapshot(RawBudgetPolicySnapshot {
        policies: vec![raw_policy(10_000, true)],
    })
    .unwrap();

    assert!(!service.is_ready());
    service.publish(snapshot).await.unwrap();

    assert!(service.is_ready());
    assert_eq!(
        store
            .policies
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .as_slice(),
        &[RuntimeBudgetPolicy {
            policy_id: uuid::Uuid::from_u128(1).to_string(),
            client_id: uuid::Uuid::from_u128(2).to_string(),
            quota: 10_000,
            period_hours: 24,
        }]
    );
}
