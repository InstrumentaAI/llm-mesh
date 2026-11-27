use std::{
    collections::HashSet,
    sync::{Arc, atomic::Ordering},
};

use arc_swap::ArcSwap;

use super::ds::{
    InMemoryModelRoutingProvider, ModelRoutingSnapshot, ModelRoutingSnapshotError,
    RawModelRoutingSnapshot,
};
use uuid::Uuid;

/// Supplies the current immutable model-routing snapshot to policy evaluation.
pub trait ModelRoutingProvider: Send + Sync {
    fn current_routes(&self) -> Arc<ModelRoutingSnapshot>;
}

/// Publishes a complete validated model-routing snapshot.
pub trait ModelRoutingSnapshotPublisher: Send + Sync {
    fn publish(&self, snapshot: ModelRoutingSnapshot);
}

impl ModelRoutingSnapshot {
    /// Creates a snapshot from alias-to-model-ID entries.
    pub fn new(aliases: impl IntoIterator<Item = (String, Uuid)>) -> Self {
        Self {
            model_ids_by_alias: aliases.into_iter().collect(),
        }
    }

    /// Returns the canonical model ID a configured alias references, if any.
    pub fn model_id_for_alias(&self, name: &str) -> Option<Uuid> {
        self.model_ids_by_alias.get(name).copied()
    }
}

impl InMemoryModelRoutingProvider {
    pub fn new(snapshot: ModelRoutingSnapshot) -> Self {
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
    pub fn replace(&self, snapshot: ModelRoutingSnapshot) {
        self.current.store(Arc::new(snapshot));
        self.has_published.store(true, Ordering::Release);
    }
}

impl ModelRoutingProvider for InMemoryModelRoutingProvider {
    fn current_routes(&self) -> Arc<ModelRoutingSnapshot> {
        self.current.load_full()
    }
}

impl ModelRoutingSnapshotPublisher for InMemoryModelRoutingProvider {
    fn publish(&self, snapshot: ModelRoutingSnapshot) {
        self.replace(snapshot);
    }
}

/**
Validates raw routing configuration and builds one immutable snapshot.

The complete candidate is rejected when any record is invalid, leaving the last-known-good
snapshot active. Provider and upstream-model data are deliberately absent: policy resolution
retrieves both from the canonical model catalog using the stored model ID.
*/
pub fn build_model_routing_snapshot(
    raw: RawModelRoutingSnapshot,
) -> Result<ModelRoutingSnapshot, ModelRoutingSnapshotError> {
    let mut aliases = HashSet::with_capacity(raw.routes.len());
    let mut routes = Vec::with_capacity(raw.routes.len());

    for record in raw.routes {
        let alias = record.alias.trim().to_owned();
        if alias.is_empty() {
            return Err(ModelRoutingSnapshotError::EmptyAlias);
        }
        if !aliases.insert(alias.clone()) {
            return Err(ModelRoutingSnapshotError::DuplicateAlias { alias });
        }

        if record.model_id.is_nil() {
            return Err(ModelRoutingSnapshotError::NilModelId { alias });
        }

        routes.push((alias, record.model_id));
    }

    Ok(ModelRoutingSnapshot::new(routes))
}
