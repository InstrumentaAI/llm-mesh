use std::{collections::HashMap, sync::atomic::AtomicBool};

use arc_swap::ArcSwap;
use thiserror::Error;
use uuid::Uuid;

/// Effect of one client-to-model permission rule.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ModelPermissionEffect {
    Allow,
    Deny,
}

/// Complete immutable client-to-model permission configuration.
#[derive(Default)]
pub struct ModelPermissionSnapshot {
    pub(super) permissions: HashMap<(Uuid, Uuid), ModelPermissionEffect>,
}

/// Unvalidated permission row loaded from durable configuration storage.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RawModelPermissionRecord {
    pub client_id: Uuid,
    pub model_id: Uuid,
    pub effect: String,
}

/// Complete candidate permission configuration returned by one load.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RawModelPermissionSnapshot {
    pub permissions: Vec<RawModelPermissionRecord>,
}

/// Validation failures that prevent a permission snapshot from being published.
#[derive(Debug, Error, Eq, PartialEq)]
pub enum ModelPermissionSnapshotError {
    #[error("client {client_id} has unsupported permission effect '{effect}' for model {model_id}")]
    UnsupportedEffect {
        client_id: Uuid,
        model_id: Uuid,
        effect: String,
    },
    #[error("client {client_id} has more than one permission for model {model_id}")]
    DuplicatePermission { client_id: Uuid, model_id: Uuid },
}

/// Atomically replaceable in-memory permission snapshot provider.
pub struct InMemoryModelPermissionProvider {
    pub(super) current: ArcSwap<ModelPermissionSnapshot>,
    pub(super) has_published: AtomicBool,
}
