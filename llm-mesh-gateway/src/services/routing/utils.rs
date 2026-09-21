use std::sync::Arc;

use arc_swap::ArcSwap;

use super::ds::{InMemoryModelRoutingProvider, ModelRoutingSnapshot, RouteTarget};

/// Supplies the current immutable model-routing snapshot to policy evaluation.
pub trait ModelRoutingProvider: Send + Sync {
    fn current_routes(&self) -> Arc<ModelRoutingSnapshot>;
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

impl InMemoryModelRoutingProvider {
    pub fn new(snapshot: ModelRoutingSnapshot) -> Self {
        Self {
            current: ArcSwap::from_pointee(snapshot),
        }
    }

    /// Replaces the active snapshot while in-flight requests retain the old one.
    pub fn replace(&self, snapshot: ModelRoutingSnapshot) {
        self.current.store(Arc::new(snapshot));
    }
}

impl ModelRoutingProvider for InMemoryModelRoutingProvider {
    fn current_routes(&self) -> Arc<ModelRoutingSnapshot> {
        self.current.load_full()
    }
}
