use thiserror::Error;
use uuid::Uuid;

use crate::stores::UsageStoreError;

/// One validated client token-quota policy.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BudgetPolicy {
    pub id: Uuid,
    pub client_id: Uuid,
    pub quota: u64,
    pub period: String,
    pub timezone: String,
}

/// Complete validated set of active client token-quota policies.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct BudgetPolicySnapshot {
    pub policies: Vec<BudgetPolicy>,
}

/// Unvalidated budget-policy row loaded from durable configuration.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RawBudgetPolicyRecord {
    pub id: Uuid,
    pub client_id: Uuid,
    pub limit_amount: i64,
    pub period: String,
    pub timezone: String,
    pub enabled: bool,
}

/// Complete unvalidated budget-policy configuration loaded in one cycle.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RawBudgetPolicySnapshot {
    pub policies: Vec<RawBudgetPolicyRecord>,
}

/// Failures that prevent a candidate budget-policy snapshot from being published.
#[derive(Debug, Error, Eq, PartialEq)]
pub enum BudgetPolicySnapshotError {
    #[error("budget policy '{policy_id}' has a non-positive token quota")]
    NonPositiveQuota { policy_id: Uuid },
    #[error("budget policy '{policy_id}' has an empty period")]
    EmptyPeriod { policy_id: Uuid },
    #[error("budget policy '{policy_id}' has an empty timezone")]
    EmptyTimezone { policy_id: Uuid },
    #[error("client '{client_id}' has more than one active budget policy")]
    DuplicateClient { client_id: Uuid },
}

/// Failure while publishing validated policies to shared runtime storage.
#[derive(Debug, Error)]
pub enum BudgetPolicyPublicationError {
    #[error("failed to publish budget policies: {0}")]
    Store(#[from] UsageStoreError),
}
