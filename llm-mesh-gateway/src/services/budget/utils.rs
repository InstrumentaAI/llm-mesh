use std::collections::HashSet;

use async_trait::async_trait;

use super::{
    BudgetPolicy, BudgetPolicyPublicationError, BudgetPolicySnapshot, BudgetPolicySnapshotError,
    RawBudgetPolicySnapshot,
};

/// Publishes one complete validated budget-policy snapshot.
#[async_trait]
pub trait BudgetPolicySnapshotPublisher: Send + Sync {
    async fn publish(
        &self,
        snapshot: BudgetPolicySnapshot,
    ) -> Result<(), BudgetPolicyPublicationError>;
}

/// Validates raw policies and returns only the active client policies.
pub fn build_budget_policy_snapshot(
    raw: RawBudgetPolicySnapshot,
) -> Result<BudgetPolicySnapshot, BudgetPolicySnapshotError> {
    let mut client_ids = HashSet::with_capacity(raw.policies.len());
    let mut policies = Vec::with_capacity(raw.policies.len());

    for record in raw.policies.into_iter().filter(|record| record.enabled) {
        let Ok(quota) = u64::try_from(record.limit_amount) else {
            return Err(BudgetPolicySnapshotError::NonPositiveQuota {
                policy_id: record.id,
            });
        };
        if quota == 0 {
            return Err(BudgetPolicySnapshotError::NonPositiveQuota {
                policy_id: record.id,
            });
        }

        let Ok(period_hours) = u32::try_from(record.period_hours) else {
            return Err(BudgetPolicySnapshotError::NonPositivePeriodHours {
                policy_id: record.id,
            });
        };
        if period_hours == 0 {
            return Err(BudgetPolicySnapshotError::NonPositivePeriodHours {
                policy_id: record.id,
            });
        }

        if !client_ids.insert(record.client_id) {
            return Err(BudgetPolicySnapshotError::DuplicateClient {
                client_id: record.client_id,
            });
        }

        policies.push(BudgetPolicy {
            id: record.id,
            client_id: record.client_id,
            quota,
            period_hours,
        });
    }

    Ok(BudgetPolicySnapshot { policies })
}
