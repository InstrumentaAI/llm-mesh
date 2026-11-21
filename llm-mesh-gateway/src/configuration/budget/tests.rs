use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use uuid::Uuid;

use super::*;
use crate::services::{BudgetPolicyPublicationError, BudgetPolicySnapshot};
use crate::stores::{
    ConfigurationStoreError, StoredClientAuthenticationRecord, StoredModelCatalogRecord,
    StoredModelPermissionRecord, StoredProviderConfigurationRecord, StoredRateLimitPolicyRecord,
};

struct StaticConfigurationStore(Vec<StoredBudgetPolicyRecord>);

#[async_trait]
impl ConfigurationStore for StaticConfigurationStore {
    async fn list_clients(
        &self,
    ) -> Result<Vec<StoredClientAuthenticationRecord>, ConfigurationStoreError> {
        Ok(Vec::new())
    }

    async fn load_model_catalog(
        &self,
    ) -> Result<Vec<StoredModelCatalogRecord>, ConfigurationStoreError> {
        Ok(Vec::new())
    }

    async fn load_budget_policies(
        &self,
    ) -> Result<Vec<StoredBudgetPolicyRecord>, ConfigurationStoreError> {
        Ok(self.0.clone())
    }

    async fn load_model_permissions(
        &self,
    ) -> Result<Vec<StoredModelPermissionRecord>, ConfigurationStoreError> {
        Ok(Vec::new())
    }

    async fn load_rate_limit_policies(
        &self,
    ) -> Result<Vec<StoredRateLimitPolicyRecord>, ConfigurationStoreError> {
        Ok(Vec::new())
    }

    async fn load_provider_configurations(
        &self,
    ) -> Result<Vec<StoredProviderConfigurationRecord>, ConfigurationStoreError> {
        Ok(Vec::new())
    }
}

#[derive(Default)]
struct RecordingPublisher(Mutex<Option<BudgetPolicySnapshot>>);

#[async_trait]
impl BudgetPolicySnapshotPublisher for RecordingPublisher {
    async fn publish(
        &self,
        snapshot: BudgetPolicySnapshot,
    ) -> Result<(), BudgetPolicyPublicationError> {
        *self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(snapshot);
        Ok(())
    }
}

fn stored_policy() -> StoredBudgetPolicyRecord {
    StoredBudgetPolicyRecord {
        id: Uuid::from_u128(1),
        client_id: Uuid::from_u128(2),
        limit_amount: 50_000,
        period_hours: 24,
        enabled: true,
    }
}

#[tokio::test]
async fn store_backed_source_maps_budget_policy_records() {
    let source = StoreBackedBudgetPolicySource::new(Arc::new(StaticConfigurationStore(vec![
        stored_policy(),
    ])));

    let snapshot = source.load_budget_policies().await.unwrap();

    assert_eq!(
        snapshot.policies,
        vec![RawBudgetPolicyRecord {
            id: Uuid::from_u128(1),
            client_id: Uuid::from_u128(2),
            limit_amount: 50_000,
            period_hours: 24,
            enabled: true,
        }]
    );
}

#[tokio::test]
async fn loader_validates_and_publishes_budget_policies() {
    let publisher = Arc::new(RecordingPublisher::default());
    let loader = BudgetPolicyConfigurationLoader::from_store(
        Arc::new(StaticConfigurationStore(vec![stored_policy()])),
        publisher.clone(),
    );

    loader.load().await.unwrap();

    let published = publisher
        .0
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    assert_eq!(published.as_ref().unwrap().policies[0].quota, 50_000);
}
