use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use arc_swap::ArcSwap;
use uuid::Uuid;

use crate::providers::{Provider, ProviderSnapshot, ProviderSnapshotPublisher};

/// Resolves a configured provider connection to its runtime adapter.
pub trait ProviderService: Send + Sync {
    fn provider(&self, provider_id: Uuid) -> Option<Arc<dyn Provider>>;
}

/// In-process provider adapters replaced atomically by the configuration loader.
pub struct InMemoryProviderService {
    current: ArcSwap<ProviderSnapshot>,
    has_published: AtomicBool,
}

impl InMemoryProviderService {
    pub fn new(snapshot: ProviderSnapshot) -> Self {
        Self {
            current: ArcSwap::from_pointee(snapshot),
            has_published: AtomicBool::new(false),
        }
    }

    /// Returns whether the provider loader has published its first complete snapshot.
    pub fn is_ready(&self) -> bool {
        self.has_published.load(Ordering::Acquire)
    }

    /// Replaces every configured adapter while in-flight requests retain their current adapters.
    pub fn replace(&self, providers: ProviderSnapshot) {
        self.current.store(Arc::new(providers));
        self.has_published.store(true, Ordering::Release);
    }
}

impl Default for InMemoryProviderService {
    fn default() -> Self {
        Self::new(ProviderSnapshot::default())
    }
}

impl ProviderService for InMemoryProviderService {
    fn provider(&self, provider_id: Uuid) -> Option<Arc<dyn Provider>> {
        self.current.load().get(&provider_id).cloned()
    }
}

impl ProviderSnapshotPublisher for InMemoryProviderService {
    fn publish(&self, providers: ProviderSnapshot) {
        self.replace(providers);
    }
}

#[cfg(test)]
mod tests;
