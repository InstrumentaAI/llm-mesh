use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
};

use crate::providers::ProviderName;

/// A concrete provider and model an alias or raw name resolves to.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RouteTarget {
    pub provider: ProviderName,
    pub provider_model: String,
}

/// Immutable model aliases consumed by the data-plane routing path.
#[derive(Default)]
pub struct ModelRoutingSnapshot {
    targets_by_alias: HashMap<String, RouteTarget>,
}

impl ModelRoutingSnapshot {
    /// Creates a snapshot from alias-to-target entries.
    pub fn new(aliases: impl IntoIterator<Item = (String, RouteTarget)>) -> Self {
        Self {
            targets_by_alias: aliases.into_iter().collect(),
        }
    }

    /// Returns the target a configured alias resolves to, if any.
    pub fn target_for_alias(&self, name: &str) -> Option<&RouteTarget> {
        self.targets_by_alias.get(name)
    }
}

/// Supplies the current immutable model-routing snapshot to policy evaluation.
pub trait ModelRoutingProvider: Send + Sync {
    fn current_routes(&self) -> Arc<ModelRoutingSnapshot>;
}

/// In-process snapshot provider used until the configuration worker is added.
pub struct InMemoryModelRoutingProvider {
    current: RwLock<Arc<ModelRoutingSnapshot>>,
}

impl InMemoryModelRoutingProvider {
    pub fn new(snapshot: ModelRoutingSnapshot) -> Self {
        Self {
            current: RwLock::new(Arc::new(snapshot)),
        }
    }

    /// Replaces the active snapshot while in-flight requests retain the old one.
    pub fn replace(&self, snapshot: ModelRoutingSnapshot) {
        let mut current = self
            .current
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *current = Arc::new(snapshot);
    }
}

impl ModelRoutingProvider for InMemoryModelRoutingProvider {
    fn current_routes(&self) -> Arc<ModelRoutingSnapshot> {
        self.current
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }
}
