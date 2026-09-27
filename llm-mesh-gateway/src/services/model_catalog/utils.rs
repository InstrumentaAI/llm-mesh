use std::{
    collections::HashSet,
    sync::{Arc, atomic::Ordering},
};

use arc_swap::ArcSwap;

use super::ds::{
    InMemoryModelCatalogProvider, ModelCatalogSnapshot, ModelCatalogSnapshotError,
    RawModelCatalogSnapshot,
};
use crate::{providers::ProviderName, services::routing::RouteTarget};

/// Supplies the current immutable model catalog to policy evaluation.
pub trait ModelCatalogProvider: Send + Sync {
    fn current_models(&self) -> Arc<ModelCatalogSnapshot>;
}

/// Publishes a complete validated model-catalog snapshot.
pub trait ModelCatalogSnapshotPublisher: Send + Sync {
    fn publish(&self, snapshot: ModelCatalogSnapshot);
}

impl ModelCatalogSnapshot {
    /// Creates a snapshot from model-name-to-target entries.
    pub fn new(models: impl IntoIterator<Item = (String, RouteTarget)>) -> Self {
        Self {
            targets_by_model: models.into_iter().collect(),
        }
    }

    /// Returns the target a known raw model name resolves to, if any.
    pub fn target_for_model(&self, name: &str) -> Option<&RouteTarget> {
        self.targets_by_model.get(name)
    }
}

impl InMemoryModelCatalogProvider {
    pub fn new(snapshot: ModelCatalogSnapshot) -> Self {
        Self {
            current: ArcSwap::from_pointee(snapshot),
            has_published: false.into(),
        }
    }

    /// Returns whether a validated snapshot has been published at least once.
    pub fn is_ready(&self) -> bool {
        self.has_published.load(Ordering::Acquire)
    }

    /// Replaces the active snapshot while in-flight requests retain the old one.
    pub fn replace(&self, snapshot: ModelCatalogSnapshot) {
        self.current.store(Arc::new(snapshot));
        self.has_published.store(true, Ordering::Release);
    }
}

impl ModelCatalogProvider for InMemoryModelCatalogProvider {
    fn current_models(&self) -> Arc<ModelCatalogSnapshot> {
        self.current.load_full()
    }
}

impl ModelCatalogSnapshotPublisher for InMemoryModelCatalogProvider {
    fn publish(&self, snapshot: ModelCatalogSnapshot) {
        self.replace(snapshot);
    }
}

/// Validates raw model configuration and builds one immutable catalog snapshot.
pub fn build_model_catalog_snapshot(
    raw: RawModelCatalogSnapshot,
    configured: &HashSet<ProviderName>,
) -> Result<ModelCatalogSnapshot, ModelCatalogSnapshotError> {
    let mut model_names = HashSet::with_capacity(raw.models.len());
    let mut models = Vec::with_capacity(raw.models.len());

    for record in raw.models {
        let model = record.model.trim().to_owned();
        if model.is_empty() {
            return Err(ModelCatalogSnapshotError::EmptyModelName);
        }
        if !model_names.insert(model.clone()) {
            return Err(ModelCatalogSnapshotError::DuplicateModel { model });
        }

        let provider_model = record.provider_model.trim().to_owned();
        if provider_model.is_empty() {
            return Err(ModelCatalogSnapshotError::EmptyProviderModel { model });
        }

        let Ok(provider) = ProviderName::try_from(record.provider.as_str()) else {
            return Err(ModelCatalogSnapshotError::UnsupportedProvider {
                model,
                provider: record.provider,
            });
        };
        if !configured.contains(&provider) {
            return Err(ModelCatalogSnapshotError::UnconfiguredProvider { model, provider });
        }

        models.push((
            model,
            RouteTarget {
                provider,
                provider_model,
            },
        ));
    }

    Ok(ModelCatalogSnapshot::new(models))
}
