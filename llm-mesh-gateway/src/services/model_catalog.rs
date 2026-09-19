use std::{collections::HashMap, sync::Arc};

use arc_swap::ArcSwap;

use crate::services::routing::RouteTarget;

/**
Immutable known models consumed by the data-plane routing path.

A raw (non-aliased) model name is only routed if it appears here; this is what lets the gateway
reject an unknown or misspelled model instead of forwarding it to a provider and letting the
provider reject it instead.

```text
ModelCatalogSnapshot {
    "gpt-4o" -> RouteTarget { provider: OpenAi, provider_model: "gpt-4o" },
    "gpt-4o-mini" -> RouteTarget { provider: OpenAi, provider_model: "gpt-4o-mini" },
}
```
*/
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

/**
In-process snapshot provider used until the configuration worker is added.

Reads and writes use `ArcSwap`, so a request holds the `Arc` it loaded even after a later
`replace()` publishes a new snapshot.

```text
InMemoryModelCatalogProvider {
    current: ArcSwap(ModelCatalogSnapshot N),
}
```
*/
pub struct InMemoryModelCatalogProvider {
    current: ArcSwap<ModelCatalogSnapshot>,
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
