/// Defines the persistence operations required by the usage service.
///
/// Domain-specific usage operations will be added as usage tracking is
/// implemented. Keeping this boundary independent of Redis allows another
/// storage implementation to be introduced without changing the service.
pub trait UsageStore: Send + Sync {}

/// Redis-backed usage storage.
///
/// The Redis client and storage operations will be added when usage tracking is
/// implemented.
#[derive(Default)]
pub struct RedisUsageStore;

impl UsageStore for RedisUsageStore {}
