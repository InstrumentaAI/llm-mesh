use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use async_trait::async_trait;

use super::{BudgetPolicyPublicationError, BudgetPolicySnapshot, BudgetPolicySnapshotPublisher};
use crate::stores::{RuntimeBudgetPolicy, UsageStore};

/// Publishes budget-policy definitions to shared runtime storage.
pub struct BudgetPolicyService {
    store: Arc<dyn UsageStore>,
    has_published: AtomicBool,
}

impl BudgetPolicyService {
    pub fn new(store: Arc<dyn UsageStore>) -> Self {
        Self {
            store,
            has_published: AtomicBool::new(false),
        }
    }

    /// Returns whether an initial complete policy set has been published.
    pub fn is_ready(&self) -> bool {
        self.has_published.load(Ordering::Acquire)
    }
}

#[async_trait]
impl BudgetPolicySnapshotPublisher for BudgetPolicyService {
    async fn publish(
        &self,
        snapshot: BudgetPolicySnapshot,
    ) -> Result<(), BudgetPolicyPublicationError> {
        let policies = snapshot
            .policies
            .into_iter()
            .map(|policy| RuntimeBudgetPolicy {
                policy_id: policy.id.to_string(),
                client_id: policy.client_id.to_string(),
                quota: policy.quota,
                period: policy.period,
                timezone: policy.timezone,
            })
            .collect::<Vec<_>>();

        self.store.replace_budget_policies(&policies).await?;
        self.has_published.store(true, Ordering::Release);
        Ok(())
    }
}
