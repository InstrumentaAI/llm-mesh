use std::time::{SystemTime, UNIX_EPOCH};

#[path = "../src/stores/redis.rs"]
mod redis;
#[path = "../src/stores/usage.rs"]
mod usage;

use redis::RedisUsageStore;
use usage::{UsageStore, UsageStoreError};

#[tokio::test]
#[ignore = "requires a running Redis cluster"]
async fn stores_and_reads_usage() {
    let store = RedisUsageStore::new()
        .await
        .expect("Redis usage store should connect");
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock should be after the Unix epoch")
        .as_nanos();
    let key = format!("llm-mesh:test:usage:{}:{timestamp}", std::process::id());

    store
        .set_usage(&key, 10)
        .await
        .expect("usage should be stored");
    let usage = store.get_usage(&key).await.expect("usage should be read");

    assert_eq!(usage, 10);

    let usage = store
        .increment_usage(&key, 5)
        .await
        .expect("usage should be incremented");

    assert_eq!(usage, 15);

    store
        .reset_usage(&key)
        .await
        .expect("usage should be reset");
    let usage = store
        .get_usage(&key)
        .await
        .expect("reset usage should be read");

    assert_eq!(usage, 0);

    store
        .delete_usage(&key)
        .await
        .expect("test usage should be deleted");
}
