use std::{
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use async_trait::async_trait;
use uuid::Uuid;

use super::ds::{DefaultUsageLimitService, RequestLimitContext, RequestLimitError};
use super::utils::UsageLimitService;
use crate::stores::UsageStore;

const SECONDS_PER_HOUR: u64 = 60 * 60;

impl DefaultUsageLimitService {
    /// Creates a request-limit service backed by the provided usage store.
    pub fn new(store: Arc<dyn UsageStore>) -> Self {
        Self { store }
    }
}

#[async_trait]
impl UsageLimitService for DefaultUsageLimitService {
    async fn validate_limits(
        &self,
        client_id: Uuid,
    ) -> Result<Option<RequestLimitContext>, RequestLimitError> {
        // TODO(v2): Atomically reserve estimated usage during admission. V1 checks current usage
        // before the provider call and records actual usage afterward, so another gateway instance
        // can pass validation before the completed request is recorded. Enforcement is therefore
        // eventually consistent and may exceed the quota briefly.
        let Some(policy) = self
            .store
            .get_budget_policy(&client_id.to_string())
            .await
            .map_err(store_unavailable)?
        else {
            return Ok(None);
        };

        let context = RequestLimitContext {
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
            return Err(RequestLimitError::QuotaExceeded {
                current,
                quota: policy.quota,
            });
        }

        Ok(Some(context))
    }

    async fn update_usage(
        &self,
        context: &RequestLimitContext,
        tokens: u64,
    ) -> Result<(), RequestLimitError> {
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

    async fn check_readiness(&self) -> Result<(), RequestLimitError> {
        self.store
            .ping()
            .await
            .map_err(|error| RequestLimitError::Unavailable(error.to_string()))
    }
}

pub(super) struct QuotaWindow {
    pub(super) key: String,
    pub(super) expires_at: u64,
}

fn unix_timestamp() -> Result<u64, RequestLimitError> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .map_err(|error| RequestLimitError::Tracking(error.to_string()))
}

pub(super) fn quota_window(
    context: &RequestLimitContext,
    now: u64,
) -> Result<QuotaWindow, RequestLimitError> {
    let period_seconds = u64::from(context.period_hours)
        .checked_mul(SECONDS_PER_HOUR)
        .filter(|period| *period > 0)
        .ok_or_else(|| RequestLimitError::Tracking("quota period is invalid".to_owned()))?;
    let window_id = now / period_seconds;
    let expires_at = window_id
        .checked_add(1)
        .and_then(|next| next.checked_mul(period_seconds))
        .ok_or_else(|| RequestLimitError::Tracking("quota window exceeds time range".to_owned()))?;

    Ok(QuotaWindow {
        key: format!("llm-mesh:usage:{{{}}}:{window_id}", context.policy_id),
        expires_at,
    })
}

fn store_unavailable(error: impl ToString) -> RequestLimitError {
    RequestLimitError::Unavailable(error.to_string())
}

/// Creates a request-limit service backed by the provided usage store.
pub fn default_usage_limit_service(store: Arc<dyn UsageStore>) -> Arc<dyn UsageLimitService> {
    Arc::new(DefaultUsageLimitService::new(store))
}
