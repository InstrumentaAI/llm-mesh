use std::{collections::HashMap, sync::atomic::AtomicBool};

use arc_swap::ArcSwap;
use thiserror::Error;
use uuid::Uuid;

use crate::services::routing::RouteTarget;

/**
Immutable known models consumed by the data-plane routing path.

A raw (non-aliased) model name is only routed if it appears here; this is what lets the gateway
reject an unknown or misspelled model instead of forwarding it to a provider and letting the
provider reject it instead.

```text
ModelCatalogSnapshot {
    "local-openai/gpt-4o" -> RouteTarget {
        model_id,
        provider_id,
        provider: OpenAi,
        provider_model: "gpt-4o",
    },
}
```
*/
#[derive(Default)]
pub struct ModelCatalogSnapshot {
    pub(super) models_by_catalog_name: HashMap<String, ModelCatalogEntry>,
    pub(super) catalog_names_by_id: HashMap<Uuid, String>,
    pub(super) model_ids_by_provider_model: HashMap<String, Vec<Uuid>>,
}

/// Validated model metadata retained in the active catalog snapshot.
pub struct ModelCatalogEntry {
    pub(super) target: RouteTarget,
    pub(super) created_at: i64,
}

/// Unvalidated model-catalog entry loaded through a configuration source.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RawModelCatalogRecord {
    pub model_id: Uuid,
    pub catalog_name: String,
    pub provider_id: Uuid,
    pub provider: String,
    pub provider_model: String,
    pub created_at: i64,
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
    EmptyCatalogName,
    #[error("model catalog entry '{catalog_name}' has an empty provider model")]
    EmptyProviderModel { catalog_name: String },
    #[error("model catalog entry '{catalog_name}' uses unsupported provider '{provider}'")]
    UnsupportedProvider {
        catalog_name: String,
        provider: String,
    },
    #[error("model catalog name '{catalog_name}' appears more than once")]
    DuplicateCatalogName { catalog_name: String },
    #[error("model ID '{model_id}' appears more than once")]
    DuplicateModelId { model_id: Uuid },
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
