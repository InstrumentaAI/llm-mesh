use std::sync::Arc;

/// Defines how the gateway accounts for and limits caller usage.
///
/// A later implementation will use Redis for low-latency limits and PostgreSQL
/// for durable usage and cost records.
pub trait UsageService: Send + Sync {}

/// Placeholder usage implementation used until limits and usage tracking exist.
#[derive(Default)]
pub struct NoopUsageService;

impl UsageService for NoopUsageService {}

/// Creates the initial usage service dependency.
pub fn default_usage_service() -> Arc<dyn UsageService> {
    return Arc::new(NoopUsageService);
}
