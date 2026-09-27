use std::{
    collections::HashSet,
    sync::{Arc, atomic::Ordering},
};

use arc_swap::ArcSwap;

use super::ds::{
    InMemoryModelRoutingProvider, ModelRoutingSnapshot, ModelRoutingSnapshotError,
    RawModelRoutingSnapshot, RouteTarget,
};
use crate::providers::ProviderName;

/// Supplies the current immutable model-routing snapshot to policy evaluation.
pub trait ModelRoutingProvider: Send + Sync {
    fn current_routes(&self) -> Arc<ModelRoutingSnapshot>;
}

/// Publishes a complete validated model-routing snapshot.
pub trait ModelRoutingSnapshotPublisher: Send + Sync {
    fn publish(&self, snapshot: ModelRoutingSnapshot);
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

`configured` is the set of providers this deployment can actually call. An alias naming a
provider outside it is rejected, so a gateway never reports ready while holding routes it cannot
serve. The complete candidate is rejected when any record is invalid, leaving the last-known-good
snapshot active.
*/
pub fn build_model_routing_snapshot(
    raw: RawModelRoutingSnapshot,
    configured: &HashSet<ProviderName>,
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

        let provider_model = record.provider_model.trim().to_owned();
        if provider_model.is_empty() {
            return Err(ModelRoutingSnapshotError::EmptyProviderModel { alias });
        }

        let Ok(provider) = ProviderName::try_from(record.provider.as_str()) else {
            return Err(ModelRoutingSnapshotError::UnsupportedProvider {
                alias,
                provider: record.provider,
            });
        };
        if !configured.contains(&provider) {
            return Err(ModelRoutingSnapshotError::UnconfiguredProvider { alias, provider });
        }

        routes.push((
            alias,
            RouteTarget {
                provider,
                provider_model,
            },
        ));
    }

    Ok(ModelRoutingSnapshot::new(routes))
}
