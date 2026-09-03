use super::UsageStore;

/// Redis-backed usage storage.
///
/// The Redis client and storage operations will be added when usage tracking is
/// implemented.
#[derive(Default)]
pub struct RedisUsageStore;

impl UsageStore for RedisUsageStore {}
