use std::sync::{Arc, atomic::Ordering};

use arc_swap::ArcSwap;
use uuid::Uuid;

use super::ds::{
    InMemoryModelPermissionProvider, ModelPermissionEffect, ModelPermissionSnapshot,
    ModelPermissionSnapshotError, RawModelPermissionSnapshot,
};

/// Supplies the current immutable client-to-model permission snapshot.
pub trait ModelPermissionProvider: Send + Sync {
    fn current_permissions(&self) -> Arc<ModelPermissionSnapshot>;
}

/// Publishes one complete validated client-to-model permission snapshot.
pub trait ModelPermissionSnapshotPublisher: Send + Sync {
    fn publish(&self, snapshot: ModelPermissionSnapshot);
}

impl ModelPermissionSnapshot {
    /// Creates a snapshot from validated client, model, and effect entries.
    pub fn new(
        permissions: impl IntoIterator<Item = ((Uuid, Uuid), ModelPermissionEffect)>,
    ) -> Self {
        Self {
            permissions: permissions.into_iter().collect(),
        }
    }

    /// Returns the configured effect for one client and concrete model.
    pub fn effect_for(&self, client_id: Uuid, model_id: Uuid) -> Option<ModelPermissionEffect> {
        self.permissions.get(&(client_id, model_id)).copied()
    }
}

impl InMemoryModelPermissionProvider {
    pub fn new(snapshot: ModelPermissionSnapshot) -> Self {
        Self {
            current: ArcSwap::from_pointee(snapshot),
            has_published: false.into(),
        }
    }

    /// Returns whether a validated snapshot has been published at least once.
    pub fn is_ready(&self) -> bool {
        self.has_published.load(Ordering::Acquire)
    }

    /// Replaces the active snapshot while existing readers retain the previous one.
    pub fn replace(&self, snapshot: ModelPermissionSnapshot) {
        self.current.store(Arc::new(snapshot));
        self.has_published.store(true, Ordering::Release);
    }
}

impl ModelPermissionProvider for InMemoryModelPermissionProvider {
    fn current_permissions(&self) -> Arc<ModelPermissionSnapshot> {
        self.current.load_full()
    }
}

impl ModelPermissionSnapshotPublisher for InMemoryModelPermissionProvider {
    fn publish(&self, snapshot: ModelPermissionSnapshot) {
        self.replace(snapshot);
    }
}

/// Validates raw permission records and builds one immutable snapshot.
pub fn build_model_permission_snapshot(
    raw: RawModelPermissionSnapshot,
) -> Result<ModelPermissionSnapshot, ModelPermissionSnapshotError> {
    let mut permissions = Vec::with_capacity(raw.permissions.len());
    let mut seen = std::collections::HashSet::with_capacity(raw.permissions.len());

    for permission in raw.permissions {
        let key = (permission.client_id, permission.model_id);
        if !seen.insert(key) {
            return Err(ModelPermissionSnapshotError::DuplicatePermission {
                client_id: permission.client_id,
                model_id: permission.model_id,
            });
        }

        let effect = match permission.effect.as_str() {
            "allow" => ModelPermissionEffect::Allow,
            "deny" => ModelPermissionEffect::Deny,
            _ => {
                return Err(ModelPermissionSnapshotError::UnsupportedEffect {
                    client_id: permission.client_id,
                    model_id: permission.model_id,
                    effect: permission.effect,
                });
            }
        };
        permissions.push((key, effect));
    }

    Ok(ModelPermissionSnapshot::new(permissions))
}
