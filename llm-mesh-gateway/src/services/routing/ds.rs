use std::collections::HashMap;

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
    pub(super) targets_by_alias: HashMap<String, RouteTarget>,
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
    pub(super) current: ArcSwap<ModelRoutingSnapshot>,
}
