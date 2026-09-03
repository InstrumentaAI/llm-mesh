use std::env;

use redis::{RedisResult, cluster::ClusterClient};

use super::UsageStore;

const REDIS_CLUSTER_NODES_ENV: &str = "REDIS_CLUSTER_NODES";
const DEFAULT_REDIS_CLUSTER_NODE: &str = "redis://127.0.0.1:6379/";

/// Redis cluster configuration loaded from the process environment.
pub struct RedisConfig {
    pub nodes: Vec<String>,
}

impl RedisConfig {
    /// Loads comma-separated Redis seed node URLs from the environment.
    pub fn from_env() -> Self {
        let configured_nodes = env::var(REDIS_CLUSTER_NODES_ENV)
            .unwrap_or_else(|_| DEFAULT_REDIS_CLUSTER_NODE.to_owned());
        let nodes = configured_nodes
            .split(',')
            .map(str::trim)
            .filter(|node| !node.is_empty())
            .map(str::to_owned)
            .collect();

        Self { nodes }
    }
}

/// Redis-backed usage storage.
pub struct RedisUsageStore {
    client: ClusterClient,
}

impl RedisUsageStore {
    /// Creates a store from comma-separated Redis seed nodes in the environment.
    pub fn new() -> RedisResult<Self> {
        let nodes = Self::get_nodes();
        Self::from_nodes(nodes)
    }

    /// Creates a store from the provided Redis cluster seed node URLs.
    pub fn from_nodes(nodes: Vec<String>) -> RedisResult<Self> {
        let client = ClusterClient::new(nodes)?;

        Ok(Self { client })
    }

    /// Returns Redis cluster seed nodes configured through the environment.
    pub fn get_nodes() -> Vec<String> {
        RedisConfig::from_env().nodes
    }

    /// Returns the underlying cluster client.
    pub fn get_client(&self) -> &ClusterClient {
        &self.client
    }
}

impl UsageStore for RedisUsageStore {}
