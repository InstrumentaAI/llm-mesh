use std::env;

use redis::{
    RedisResult,
    cluster::{ClusterClient, ClusterClientBuilder},
};

use super::UsageStore;

const REDIS_CLUSTER_NODES_ENV: &str = "REDIS_CLUSTER_NODES";
const REDIS_CLUSTER_RETRIES_ENV: &str = "REDIS_CLUSTER_RETRIES";
const DEFAULT_REDIS_CLUSTER_NODE: &str = "redis://127.0.0.1:6379/";
const DEFAULT_REDIS_CLUSTER_RETRIES: u32 = 5;

/// Redis cluster configuration loaded from the process environment.
pub struct RedisConfig {
    pub nodes: Vec<String>,
    pub retries: u32,
}

impl RedisConfig {
    /// Loads comma-separated Redis seed node URLs from the environment.
    pub fn from_env_get_node() -> Vec<String> {
        let configured_nodes = env::var(REDIS_CLUSTER_NODES_ENV)
            .unwrap_or_else(|_| DEFAULT_REDIS_CLUSTER_NODE.to_owned());

        configured_nodes
            .split(',')
            .map(str::trim)
            .filter(|node| !node.is_empty())
            .map(str::to_owned)
            .collect()
    }

    /// Loads the Redis command retry count from the environment.
    pub fn from_env_get_retries() -> u32 {
        env::var(REDIS_CLUSTER_RETRIES_ENV)
            .ok()
            .and_then(|retries| retries.parse().ok())
            .unwrap_or(DEFAULT_REDIS_CLUSTER_RETRIES)
    }

    /// Loads the complete Redis configuration from the environment.
    pub fn from_env() -> Self {
        Self {
            nodes: Self::from_env_get_node(),
            retries: Self::from_env_get_retries(),
        }
    }
}

/// Redis-backed usage storage.
pub struct RedisUsageStore {
    client: ClusterClient,
}

impl RedisUsageStore {
    /// Creates a store from comma-separated Redis seed nodes in the environment.
    pub fn new() -> RedisResult<Self> {
        Self::from_config(RedisConfig::from_env())
    }

    /// Creates a store from the provided Redis configuration.
    pub fn from_config(config: RedisConfig) -> RedisResult<Self> {
        let client_result = ClusterClientBuilder::new(config.nodes)
            .retries(config.retries)
            .build();

        match client_result {
            Ok(client) => Ok(Self { client }),
            Err(error) => Err(error),
        }
    }

    /// Creates a store from the provided Redis cluster seed node URLs.
    pub fn from_nodes(nodes: Vec<String>) -> RedisResult<Self> {
        Self::from_config(RedisConfig {
            nodes,
            retries: DEFAULT_REDIS_CLUSTER_RETRIES,
        })
    }

    /// Returns Redis cluster seed nodes configured through the environment.
    pub fn get_nodes() -> Vec<String> {
        RedisConfig::from_env_get_node()
    }

    /// Returns the underlying cluster client.
    pub fn get_client(&self) -> &ClusterClient {
        &self.client
    }
}

impl UsageStore for RedisUsageStore {}
