use std::{
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use async_trait::async_trait;
use uuid::Uuid;

use super::ds::{DefaultUsageService, QuotaContext, UsageError};
use super::utils::UsageService;
use crate::stores::UsageStore;

const SECONDS_PER_HOUR: u64 = 60 * 60;

impl DefaultUsageService {
    /// Creates a usage service backed by the provided usage store.
    pub fn new(store: Arc<dyn UsageStore>) -> Self {
        Self { store }
    }
}

#[async_trait]
impl UsageService for DefaultUsageService {
    async fn validate_quota(&self, client_id: Uuid) -> Result<Option<QuotaContext>, UsageError> {
        let Some(policy) = self
            .store
            .get_budget_policy(&client_id.to_string())
            .await
            .map_err(store_unavailable)?
        else {
            return Ok(None);
        };

        let context = QuotaContext {
            policy_id: policy.policy_id,
            period_hours: policy.period_hours,
        };
        let window = quota_window(&context, unix_timestamp()?)?;
        let current = self
            .store
            .get_usage(&window.key)
            .await
            .map_err(store_unavailable)?;

        if current >= policy.quota {
            return Err(UsageError::QuotaExceeded {
                current,
                quota: policy.quota,
            });
        }

        Ok(Some(context))
    }

    async fn update_quota(&self, context: &QuotaContext, tokens: u64) -> Result<(), UsageError> {
        if tokens == 0 {
            return Ok(());
        }

        let window = quota_window(context, unix_timestamp()?)?;
        self.store
            .increment_usage(&window.key, tokens, window.expires_at)
            .await
            .map_err(store_unavailable)?;
        Ok(())
    }

    async fn check_readiness(&self) -> Result<(), UsageError> {
        self.store
            .ping()
            .await
            .map_err(|error| UsageError::Unavailable(error.to_string()))
    }
}

pub(super) struct QuotaWindow {
    pub(super) key: String,
    pub(super) expires_at: u64,
}

fn unix_timestamp() -> Result<u64, UsageError> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .map_err(|error| UsageError::Tracking(error.to_string()))
}

pub(super) fn quota_window(context: &QuotaContext, now: u64) -> Result<QuotaWindow, UsageError> {
    let period_seconds = u64::from(context.period_hours)
        .checked_mul(SECONDS_PER_HOUR)
        .filter(|period| *period > 0)
        .ok_or_else(|| UsageError::Tracking("quota period is invalid".to_owned()))?;
    let window_id = now / period_seconds;
    let expires_at = window_id
        .checked_add(1)
        .and_then(|next| next.checked_mul(period_seconds))
        .ok_or_else(|| UsageError::Tracking("quota window exceeds time range".to_owned()))?;

    Ok(QuotaWindow {
        key: format!("llm-mesh:usage:{{{}}}:{window_id}", context.policy_id),
        expires_at,
    })
}

fn store_unavailable(error: impl ToString) -> UsageError {
    UsageError::Unavailable(error.to_string())
}

/// Creates a usage service backed by the provided usage store.
pub fn default_usage_service(store: Arc<dyn UsageStore>) -> Arc<dyn UsageService> {
    Arc::new(DefaultUsageService::new(store))
}
