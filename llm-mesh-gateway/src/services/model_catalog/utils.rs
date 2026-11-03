use std::{
    collections::{HashMap, HashSet},
    fmt,
    sync::{Arc, atomic::Ordering},
};

use arc_swap::ArcSwap;

use super::ds::{
    InMemoryModelCatalogProvider, ModelCatalogSnapshot, ModelCatalogSnapshotError, ModelType,
    RawModelCatalogSnapshot, UnknownModelType,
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

/**
Model types follow the same shape as `ProviderId`: `as_str` is the only copy of each name, and
parsing searches `ALL`, so the two cannot drift apart.
*/
impl ModelType {
    /// Every model type the gateway knows, used to parse configuration.
    pub const ALL: [Self; 2] = [Self::Chat, Self::Embedding];

    /// Returns how this model type is written in configuration rows and log lines.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Chat => "chat",
            Self::Embedding => "embedding",
        }
    }
}

impl fmt::Display for ModelType {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/**
Parses a model type from configuration text.

Surrounding whitespace and letter case are normalised here, as `ProviderId` does, so every caller
reading a model type from storage applies the same rules.
*/
impl TryFrom<&str> for ModelType {
    type Error = UnknownModelType;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        let normalized = value.trim().to_ascii_lowercase();
        Self::ALL
            .into_iter()
            .find(|model_type| model_type.as_str() == normalized)
            .ok_or_else(|| UnknownModelType(value.to_owned()))
    }
}

impl ModelCatalogSnapshot {
    /// Creates a snapshot from model name, target, and type entries.
    pub fn new(models: impl IntoIterator<Item = (String, RouteTarget, ModelType)>) -> Self {
        let mut snapshot = Self::default();
        for (model, target, model_type) in models {
            snapshot.types_by_target.insert(target.clone(), model_type);
            snapshot.targets_by_model.insert(model, target);
        }
        snapshot
    }

    /// Returns the target a known raw model name resolves to, if any.
    pub fn target_for_model(&self, name: &str) -> Option<&RouteTarget> {
        self.targets_by_model.get(name)
    }

    /// Returns the type of the catalog model behind a target, if the target is in the catalog.
    pub fn model_type_for_target(&self, target: &RouteTarget) -> Option<ModelType> {
        self.types_by_target.get(target).copied()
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
    let mut model_names = HashSet::with_capacity(raw.models.len());
    let mut types_by_target = HashMap::with_capacity(raw.models.len());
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

        let Ok(provider) = ProviderId::try_from(record.provider.as_str()) else {
            return Err(ModelCatalogSnapshotError::UnsupportedProvider {
                model,
                provider: record.provider,
            });
        };

        let Ok(model_type) = ModelType::try_from(record.model_type.as_str()) else {
            return Err(ModelCatalogSnapshotError::UnsupportedModelType {
                model,
                model_type: record.model_type,
            });
        };

        // The snapshot keys types by target, so one target must not be given two types.
        let target = RouteTarget {
            provider,
            provider_model,
        };
        if let Some(existing) = types_by_target.insert(target.clone(), model_type)
            && existing != model_type
        {
            return Err(ModelCatalogSnapshotError::ConflictingModelType {
                model,
                provider_model: target.provider_model,
            });
        }

        models.push((model, target, model_type));
    }

    Ok(ModelCatalogSnapshot::new(models))
}
