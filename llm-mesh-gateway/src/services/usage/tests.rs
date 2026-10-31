use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use uuid::Uuid;

use super::{
    ds::{DefaultRequestLimitService, RequestLimitContext, RequestLimitError},
    service::quota_window,
    utils::RequestLimitService,
};
use crate::stores::{RuntimeBudgetPolicy, UsageStore, UsageStoreError};

#[derive(Default)]
struct RecordingUsageStore {
    policy: Mutex<Option<RuntimeBudgetPolicy>>,
    current: Mutex<u64>,
    increments: Mutex<Vec<(String, u64, u64)>>,
}

#[async_trait]
impl UsageStore for RecordingUsageStore {
    async fn get_budget_policy(
        &self,
        _client_id: &str,
    ) -> Result<Option<RuntimeBudgetPolicy>, UsageStoreError> {
        Ok(self
            .policy
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone())
    }

    async fn get_usage(&self, _key: &str) -> Result<u64, UsageStoreError> {
        Ok(*self
            .current
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()))
    }

    async fn increment_usage(
        &self,
        key: &str,
        amount: u64,
        expires_at: u64,
    ) -> Result<u64, UsageStoreError> {
        self.increments
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push((key.to_owned(), amount, expires_at));
        let mut current = self
            .current
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *current += amount;
        Ok(*current)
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
        _policies: &[RuntimeBudgetPolicy],
    ) -> Result<(), UsageStoreError> {
        Ok(())
    }

    async fn ping(&self) -> Result<(), UsageStoreError> {
        Ok(())
    }
}

fn policy(quota: u64) -> RuntimeBudgetPolicy {
    RuntimeBudgetPolicy {
        policy_id: "policy-1".to_owned(),
        client_id: Uuid::from_u128(1).to_string(),
        quota,
        period_hours: 24,
    }
}

#[tokio::test]
async fn client_without_a_policy_has_no_quota_context() {
    let store = Arc::new(RecordingUsageStore::default());
    let service = DefaultRequestLimitService::new(store);

    assert_eq!(
        service.validate_limits(Uuid::from_u128(1)).await.unwrap(),
        None
    );
}

#[tokio::test]
async fn validates_usage_below_the_quota() {
    let store = Arc::new(RecordingUsageStore::default());
    *store
        .policy
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(policy(100));
    *store
        .current
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = 99;
    let service = DefaultRequestLimitService::new(store);

    assert_eq!(
        service.validate_limits(Uuid::from_u128(1)).await.unwrap(),
        Some(RequestLimitContext {
            policy_id: "policy-1".to_owned(),
            period_hours: 24,
        })
    );
}

#[tokio::test]
async fn rejects_usage_at_the_quota() {
    let store = Arc::new(RecordingUsageStore::default());
    *store
        .policy
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(policy(100));
    *store
        .current
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = 100;
    let service = DefaultRequestLimitService::new(store);

    assert!(matches!(
        service.validate_limits(Uuid::from_u128(1)).await,
        Err(RequestLimitError::QuotaExceeded {
            current: 100,
            quota: 100,
        })
    ));
}

#[tokio::test]
async fn rate_limit_placeholder_returns_not_implemented() {
    let store = Arc::new(RecordingUsageStore::default());
    let service = DefaultRequestLimitService::new(store);

    assert!(matches!(
        service.validate_rate_limit(Uuid::from_u128(1)).await,
        Err(RequestLimitError::RateLimitingNotImplemented)
    ));
}

#[tokio::test]
async fn updates_the_current_window_with_actual_tokens() {
    let store = Arc::new(RecordingUsageStore::default());
    let service = DefaultRequestLimitService::new(store.clone());

    service
        .update_usage(
            &RequestLimitContext {
                policy_id: "policy-1".to_owned(),
                period_hours: 24,
            },
            25,
        )
        .await
        .unwrap();

    let increments = store
        .increments
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    assert_eq!(increments.len(), 1);
    assert!(increments[0].0.starts_with("llm-mesh:usage:{policy-1}:"));
    assert_eq!(increments[0].1, 25);
}

#[test]
fn calculates_epoch_aligned_windows() {
    let context = RequestLimitContext {
        policy_id: "policy-1".to_owned(),
        period_hours: 24,
    };

    let window = quota_window(&context, 25 * 60 * 60).unwrap();

    assert_eq!(window.key, "llm-mesh:usage:{policy-1}:1");
    assert_eq!(window.expires_at, 48 * 60 * 60);
}
