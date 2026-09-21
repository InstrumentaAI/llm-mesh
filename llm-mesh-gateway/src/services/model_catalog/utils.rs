use std::sync::Arc;

use arc_swap::ArcSwap;

use super::ds::{InMemoryModelCatalogProvider, ModelCatalogSnapshot};
use crate::services::routing::RouteTarget;

/// Supplies the current immutable model catalog to policy evaluation.
pub trait ModelCatalogProvider: Send + Sync {
    fn current_models(&self) -> Arc<ModelCatalogSnapshot>;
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
        }
    }

    /// Replaces the active snapshot while in-flight requests retain the old one.
    pub fn replace(&self, snapshot: ModelCatalogSnapshot) {
        self.current.store(Arc::new(snapshot));
    }
}

impl ModelCatalogProvider for InMemoryModelCatalogProvider {
    fn current_models(&self) -> Arc<ModelCatalogSnapshot> {
        self.current.load_full()
    }
}
