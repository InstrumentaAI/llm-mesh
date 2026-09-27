use std::{collections::HashMap, sync::atomic::AtomicBool};

use arc_swap::ArcSwap;
use thiserror::Error;

use crate::providers::ProviderName;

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

/// Unvalidated model-catalog entry loaded through a configuration source.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RawModelCatalogRecord {
    pub model: String,
    pub provider: String,
    pub provider_model: String,
}

/// Complete unvalidated model catalog loaded by one worker cycle.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RawModelCatalogSnapshot {
    pub models: Vec<RawModelCatalogRecord>,
}

/// Failures that prevent a candidate model catalog from being published.
#[derive(Debug, Error, Eq, PartialEq)]
pub enum ModelCatalogSnapshotError {
    #[error("model-catalog name cannot be empty")]
    EmptyModelName,
    #[error("model '{model}' has an empty provider model")]
    EmptyProviderModel { model: String },
    #[error("model '{model}' uses unsupported provider '{provider}'")]
    UnsupportedProvider { model: String, provider: String },
    #[error(
        "model '{model}' uses provider '{provider}', which has no configured adapter in this deployment"
    )]
    UnconfiguredProvider {
        model: String,
        provider: ProviderName,
    },
    #[error("model '{model}' appears more than once")]
    DuplicateModel { model: String },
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
    pub(super) has_published: AtomicBool,
}
