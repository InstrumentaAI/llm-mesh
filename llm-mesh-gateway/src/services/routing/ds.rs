use std::{collections::HashMap, sync::atomic::AtomicBool};

use arc_swap::ArcSwap;
use thiserror::Error;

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

/// Unvalidated routing entry loaded through a configuration source.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RawModelRoutingRecord {
    pub alias: String,
    pub provider: String,
    pub provider_model: String,
}

/// Complete unvalidated routing configuration loaded by one worker cycle.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RawModelRoutingSnapshot {
    pub routes: Vec<RawModelRoutingRecord>,
}

/// Failures that prevent a candidate routing snapshot from being published.
#[derive(Debug, Error, Eq, PartialEq)]
pub enum ModelRoutingSnapshotError {
    #[error("model-routing alias cannot be empty")]
    EmptyAlias,
    #[error("model-routing alias '{alias}' has an empty provider model")]
    EmptyProviderModel { alias: String },
    #[error("model-routing alias '{alias}' uses unsupported provider '{provider}'")]
    UnsupportedProvider { alias: String, provider: String },
    #[error(
        "model-routing alias '{alias}' uses provider '{provider}', which has no configured adapter in this deployment"
    )]
    UnconfiguredProvider {
        alias: String,
        provider: ProviderName,
    },
    #[error("model-routing alias '{alias}' appears more than once")]
    DuplicateAlias { alias: String },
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
    pub(super) has_published: AtomicBool,
}
