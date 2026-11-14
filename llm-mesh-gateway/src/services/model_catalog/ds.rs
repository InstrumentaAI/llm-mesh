use std::{collections::HashMap, sync::atomic::AtomicBool};

use arc_swap::ArcSwap;
use thiserror::Error;

use crate::services::routing::RouteTarget;

/**
Immutable known models consumed by the data-plane routing path.

A raw (non-aliased) model name is only routed if it appears here; this is what lets the gateway
reject an unknown or misspelled model instead of forwarding it to a provider and letting the
provider reject it instead.

```text
ModelCatalogSnapshot {
    targets_by_model: {
        "gpt-4o" -> RouteTarget { provider: OpenAi, provider_model: "gpt-4o" },
        "text-embedding-3-small" -> RouteTarget { provider: OpenAi, provider_model: "text-embedding-3-small" },
    },
    types_by_target: {
        RouteTarget { OpenAi, "gpt-4o" } -> Chat,
        RouteTarget { OpenAi, "text-embedding-3-small" } -> Embedding,
    },
}
```
*/
#[derive(Default)]
pub struct ModelCatalogSnapshot {
    pub(super) targets_by_model: HashMap<String, RouteTarget>,
    /// Keyed by target rather than name, so a later type check can look up an alias's resolved
    /// target the same way as a raw name.
    pub(super) types_by_target: HashMap<RouteTarget, ModelType>,
}

/// The kind of request a catalog model serves, loaded from `models.model_type`.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ModelType {
    Chat,
    Embedding,
}

/// Unvalidated model-catalog entry loaded through a configuration source.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RawModelCatalogRecord {
    pub model: String,
    pub provider: String,
    pub provider_model: String,
    pub model_type: String,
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
    #[error("model '{model}' appears more than once")]
    DuplicateModel { model: String },
    #[error("model '{model}' has unsupported model type '{model_type}'")]
    UnsupportedModelType { model: String, model_type: String },
    #[error("model '{model}' gives provider model '{provider_model}' a second model type")]
    ConflictingModelType {
        model: String,
        provider_model: String,
    },
}

/// Failure returned when configuration names a model type the gateway does not know.
#[derive(Debug, Error, Eq, PartialEq)]
#[error("unknown model type '{0}'")]
pub struct UnknownModelType(pub String);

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
