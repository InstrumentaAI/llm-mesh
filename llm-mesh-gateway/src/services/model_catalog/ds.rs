use std::collections::HashMap;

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
    pub(super) targets_by_model: HashMap<String, RouteTarget>,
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
    pub(super) current: ArcSwap<ModelCatalogSnapshot>,
}
