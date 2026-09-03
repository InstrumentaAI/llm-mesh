/// Defines the persistence operations required by the usage service.
///
/// Domain-specific usage operations will be added as usage tracking is
/// implemented. Keeping this boundary independent of Redis allows another
/// storage implementation to be introduced without changing the service.
pub trait UsageStore: Send + Sync {}
