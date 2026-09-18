use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
};

use crate::services::routing::RouteTarget;

/// Immutable known models consumed by the data-plane routing path.
///
/// A raw (non-aliased) model name is only routed if it appears here; this is
/// what lets the gateway reject an unknown or misspelled model instead of
/// forwarding it to a provider and letting the provider reject it instead.
#[derive(Default)]
pub struct ModelCatalogSnapshot {
    targets_by_model: HashMap<String, RouteTarget>,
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

/// Supplies the current immutable model catalog to policy evaluation.
pub trait ModelCatalogProvider: Send + Sync {
    fn current_models(&self) -> Arc<ModelCatalogSnapshot>;
}

/// In-process snapshot provider used until the configuration worker is added.
pub struct InMemoryModelCatalogProvider {
    current: RwLock<Arc<ModelCatalogSnapshot>>,
}

impl InMemoryModelCatalogProvider {
    pub fn new(snapshot: ModelCatalogSnapshot) -> Self {
        Self {
            current: RwLock::new(Arc::new(snapshot)),
        }
    }

    /// Replaces the active snapshot while in-flight requests retain the old one.
    pub fn replace(&self, snapshot: ModelCatalogSnapshot) {
        let mut current = self
            .current
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *current = Arc::new(snapshot);
    }
}

impl ModelCatalogProvider for InMemoryModelCatalogProvider {
    fn current_models(&self) -> Arc<ModelCatalogSnapshot> {
        self.current
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }
}
