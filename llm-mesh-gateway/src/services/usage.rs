use std::sync::Arc;

use crate::usage_stores::UsageStore;

/// Defines how the gateway accounts for and limits caller usage.
///
/// A later implementation will use Redis for low-latency limits and PostgreSQL
/// for durable usage and cost records.
pub trait UsageService: Send + Sync {}

/// Coordinates usage accounting independently of its storage implementation.
pub struct DefaultUsageService {
    store: Arc<dyn UsageStore>,
}

impl DefaultUsageService {
    /// Creates a usage service backed by the provided usage store.
    pub fn new(store: Arc<dyn UsageStore>) -> Self {
        return Self { store };
    }
}

impl UsageService for DefaultUsageService {}

/// Creates a usage service backed by the provided usage store.
pub fn default_usage_service(store: Arc<dyn UsageStore>) -> Arc<dyn UsageService> {
    return Arc::new(DefaultUsageService::new(store));
}
