use std::{
    collections::HashSet,
    sync::{Arc, atomic::Ordering},
};

use arc_swap::ArcSwap;
use uuid::Uuid;

use super::ds::{
    InMemoryModelCatalogProvider, ModelCatalogEntry, ModelCatalogSnapshot,
    ModelCatalogSnapshotError, RawModelCatalogSnapshot,
};
use crate::{providers::ProviderId, services::routing::RouteTarget};

/// Supplies the current immutable model catalog to policy evaluation.
pub trait ModelCatalogProvider: Send + Sync {
    fn current_models(&self) -> Arc<ModelCatalogSnapshot>;
}

/// Publishes a complete validated model-catalog snapshot.
pub trait ModelCatalogSnapshotPublisher: Send + Sync {
    fn publish(&self, snapshot: ModelCatalogSnapshot);
}

impl ModelCatalogSnapshot {
    /// Creates a snapshot from catalog-name-to-target entries.
    pub fn new(models: impl IntoIterator<Item = (String, RouteTarget, i64)>) -> Self {
        let mut models_by_catalog_name = std::collections::HashMap::new();
        let mut catalog_names_by_id = std::collections::HashMap::new();
        let mut model_ids_by_provider_model = std::collections::HashMap::<String, Vec<Uuid>>::new();

        for (catalog_name, target, created_at) in models {
            catalog_names_by_id.insert(target.model_id, catalog_name.clone());
            model_ids_by_provider_model
                .entry(target.provider_model.clone())
                .or_default()
                .push(target.model_id);
            models_by_catalog_name.insert(catalog_name, ModelCatalogEntry { target, created_at });
        }

        Self {
            models_by_catalog_name,
            catalog_names_by_id,
            model_ids_by_provider_model,
        }
    }

    /// Returns the target a known catalog name resolves to, if any.
    pub fn target_for_catalog_name(&self, catalog_name: &str) -> Option<&RouteTarget> {
        self.models_by_catalog_name
            .get(catalog_name)
            .map(|model| &model.target)
    }

    /// Returns the canonical target for a model UUID referenced by an alias.
    pub fn target_for_model_id(&self, model_id: Uuid) -> Option<&RouteTarget> {
        let catalog_name = self.catalog_names_by_id.get(&model_id)?;
        self.target_for_catalog_name(catalog_name)
    }

    /// Returns every configured target whose upstream model name matches.
    pub fn targets_for_provider_model<'a>(
        &'a self,
        provider_model: &str,
    ) -> impl Iterator<Item = &'a RouteTarget> + 'a {
        self.model_ids_by_provider_model
            .get(provider_model)
            .into_iter()
            .flatten()
            .filter_map(|model_id| self.target_for_model_id(*model_id))
    }

    /// Iterates over every model and its retained metadata.
    pub fn models(&self) -> impl Iterator<Item = (&str, &ModelCatalogEntry)> {
        self.models_by_catalog_name
            .iter()
            .map(|(catalog_name, model)| (catalog_name.as_str(), model))
    }
}

impl ModelCatalogEntry {
    /// Returns the provider that serves this model.
    pub fn provider(&self) -> ProviderId {
        self.target.provider
    }

    /// Returns the model creation time as a Unix timestamp in seconds.
    pub fn created_at(&self) -> i64 {
        self.created_at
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
) -> Result<ModelCatalogSnapshot, ModelCatalogSnapshotError> {
    let mut catalog_names = HashSet::with_capacity(raw.models.len());
    let mut model_ids = HashSet::with_capacity(raw.models.len());
    let mut models = Vec::with_capacity(raw.models.len());

    for record in raw.models {
        let catalog_name = record.catalog_name.trim().to_owned();
        if catalog_name.is_empty() {
            return Err(ModelCatalogSnapshotError::EmptyCatalogName);
        }
        if !catalog_names.insert(catalog_name.clone()) {
            return Err(ModelCatalogSnapshotError::DuplicateCatalogName { catalog_name });
        }
        if !model_ids.insert(record.model_id) {
            return Err(ModelCatalogSnapshotError::DuplicateModelId {
                model_id: record.model_id,
            });
        }

        let provider_model = record.provider_model.trim().to_owned();
        if provider_model.is_empty() {
            return Err(ModelCatalogSnapshotError::EmptyProviderModel { catalog_name });
        }

        let Ok(provider) = ProviderId::try_from(record.provider.as_str()) else {
            return Err(ModelCatalogSnapshotError::UnsupportedProvider {
                catalog_name,
                provider: record.provider,
            });
        };

        models.push((
            catalog_name,
            RouteTarget {
                model_id: record.model_id,
                provider_id: record.provider_id,
                provider,
                provider_model,
            },
            record.created_at,
        ));
    }

    Ok(ModelCatalogSnapshot::new(models))
}
