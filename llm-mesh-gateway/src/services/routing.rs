use std::{collections::HashMap, sync::Arc};

use arc_swap::ArcSwap;

use crate::providers::ProviderName;

/// A concrete provider and model an alias or raw name resolves to.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RouteTarget {
    pub provider: ProviderName,
    pub provider_model: String,
}

/**
Immutable model aliases consumed by the data-plane routing path.

```text
ModelRoutingSnapshot {
    "openai-small" -> RouteTarget { provider: OpenAi, provider_model: "gpt-4o-mini" },
}
```
*/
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

/**
In-process snapshot provider used until the configuration worker is added.

Reads and writes use `ArcSwap`, so a request holds the `Arc` it loaded even after a later
`replace()` publishes a new snapshot.

```text
InMemoryModelRoutingProvider {
    current: ArcSwap(ModelRoutingSnapshot N),
}
```
*/
pub struct InMemoryModelRoutingProvider {
    current: ArcSwap<ModelRoutingSnapshot>,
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
