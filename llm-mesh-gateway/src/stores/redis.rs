use std::env;

use async_trait::async_trait;
use redis::{
    ErrorKind, RedisError, RedisResult, cluster::ClusterClientBuilder,
    cluster_async::ClusterConnection,
};
use tracing::{debug, error, info, warn};

use super::{
    Admission, RateLimitCounter, RateLimitStore, RuntimeBudgetPolicy, UsageStore, UsageStoreError,
};

const REDIS_CLUSTER_NODES_ENV: &str = "REDIS_CLUSTER_NODES";
const REDIS_CLUSTER_RETRIES_ENV: &str = "REDIS_CLUSTER_RETRIES";
const DEFAULT_REDIS_CLUSTER_RETRIES: u32 = 5;
const BUDGET_POLICIES_KEY: &str = "llm-mesh:budget-policies";
const GET_BUDGET_POLICY_OPERATION: &str = "get_budget_policy";
const INCREMENT_USAGE_OPERATION: &str = "increment_usage";
const REPLACE_BUDGET_POLICIES_OPERATION: &str = "replace_budget_policies";
const ADMIT_OPERATION: &str = "admit";

const INCREMENT_USAGE_SCRIPT: &str = r#"
    local existed = redis.call('EXISTS', KEYS[1])
    local current = redis.call('INCRBY', KEYS[1], ARGV[1])
    if existed == 0 then
        redis.call('EXPIREAT', KEYS[1], ARGV[2])
    end
    return current
"#;

/**
Admission script from §3.5 of the rate-limiting RFC.

KEYS holds one counter key per policy; each key stores that policy's request count for the
current window. ARGV holds, for each key in order, its limit and then its expiry time.
The first loop checks every counter; the second runs only if all are under their limits and
increases them, setting the expiry on a key it creates. Returns 0 when the request is accepted.
Otherwise returns the 1-based index of the counter at its limit whose window ends last, because
the request cannot be accepted before that window ends.
*/
const ADMIT_SCRIPT: &str = r#"
    local rejected = 0
    local rejected_expires_at = 0
    for i, key in ipairs(KEYS) do
        local count = tonumber(redis.call('GET', key) or '0')
        local expires_at = tonumber(ARGV[2 * i])
        if count >= tonumber(ARGV[2 * i - 1]) and expires_at > rejected_expires_at then
            rejected = i
            rejected_expires_at = expires_at
        end
    end
    if rejected > 0 then
        return rejected
    end
    for i, key in ipairs(KEYS) do
        local count = redis.call('INCR', key)
        if count == 1 then
            redis.call('EXPIREAT', key, ARGV[2 * i])
        end
    end
    return 0
"#;

/// Redis cluster configuration loaded from the process environment.
struct RedisConfig {
    nodes: Vec<String>,
    retries: u32,
}

impl RedisConfig {
    /// Loads comma-separated Redis seed node URLs from the environment.
    fn from_env_get_nodes() -> RedisResult<Vec<String>> {
        let configured_nodes = match env::var(REDIS_CLUSTER_NODES_ENV) {
            Ok(nodes) => nodes,
            Err(env::VarError::NotPresent) => {
                return Err(RedisError::from((
                    ErrorKind::InvalidClientConfig,
                    "REDIS_CLUSTER_NODES must be configured",
                )));
            }
            Err(env::VarError::NotUnicode(_)) => {
                return Err(RedisError::from((
                    ErrorKind::InvalidClientConfig,
                    "REDIS_CLUSTER_NODES must contain valid Unicode",
                )));
            }
        };

        let nodes = configured_nodes
            .split(',')
            .map(str::trim)
            .filter(|node| !node.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>();

        if nodes.is_empty() {
            return Err(RedisError::from((
                ErrorKind::InvalidClientConfig,
                "REDIS_CLUSTER_NODES must contain at least one seed node",
            )));
        }

        Ok(nodes)
    }

    /// Loads the Redis command retry count from the environment.
    fn from_env_get_retries() -> u32 {
        env::var(REDIS_CLUSTER_RETRIES_ENV)
            .ok()
            .and_then(|retries| retries.parse().ok())
            .unwrap_or(DEFAULT_REDIS_CLUSTER_RETRIES)
    }

    /// Loads the complete Redis configuration from the environment.
    #[allow(clippy::question_mark)] // Keep configuration error propagation explicit.
    fn from_env() -> RedisResult<Self> {
        let nodes = match Self::from_env_get_nodes() {
            Ok(nodes) => nodes,
            Err(error) => return Err(error),
        };

        Ok(Self {
            nodes,
            retries: Self::from_env_get_retries(),
        })
    }
}

/// Redis-backed usage storage.
pub struct RedisUsageStore {
    connection: ClusterConnection,
}

impl RedisUsageStore {
    fn validate_key(key: &str, operation: &'static str) -> Result<(), UsageStoreError> {
        if key.trim().is_empty() {
            warn!(operation, "rejected Redis usage operation with empty key");
            return Err(UsageStoreError::InvalidData {
                operation,
                message: "usage key cannot be empty".to_owned(),
            });
        }

        Ok(())
    }

    fn map_redis_error(operation: &'static str, error: RedisError) -> UsageStoreError {
        warn!(operation, error_kind = ?error.kind(), error = %error, "Redis usage operation failed");

        if error.is_timeout() {
            return UsageStoreError::Timeout {
                operation,
                source: Box::new(error),
            };
        }

        match error.kind() {
            ErrorKind::AuthenticationFailed => UsageStoreError::Authentication {
                source: Box::new(error),
            },
            ErrorKind::Parse
            | ErrorKind::UnexpectedReturnType
            | ErrorKind::InvalidClientConfig
            | ErrorKind::Client
            | ErrorKind::RESP3NotSupported => UsageStoreError::InvalidData {
                operation,
                message: error.to_string(),
            },
            _ => UsageStoreError::Resource {
                operation,
                source: Box::new(error),
            },
        }
    }

    /// Creates a store from comma-separated Redis seed nodes in the environment.
    pub async fn new() -> RedisResult<Self> {
        let config = match RedisConfig::from_env() {
            Ok(config) => config,
            Err(error) => {
                error!(error = %error, "invalid Redis usage store configuration");
                return Err(error);
            }
        };

        Self::from_config(config).await
    }

    /// Creates a store from the provided Redis configuration.
    async fn from_config(config: RedisConfig) -> RedisResult<Self> {
        let node_count = config.nodes.len();
        let retries = config.retries;
        info!(node_count, retries, "initializing Redis usage store");

        let client_result = ClusterClientBuilder::new(config.nodes)
            .retries(retries)
            .build();

        let client = match client_result {
            Ok(client) => client,
            Err(error) => {
                error!(error = %error, "failed to build Redis cluster client");
                return Err(error);
            }
        };

        match client.get_async_connection().await {
            Ok(connection) => {
                info!(node_count, "Redis usage store connected");
                Ok(Self { connection })
            }
            Err(error) => {
                error!(error = %error, "failed to connect Redis usage store");
                Err(error)
            }
        }
    }

    /// Returns a handle to the reusable asynchronous cluster connection.
    fn connection(&self) -> ClusterConnection {
        self.connection.clone()
    }
}

#[async_trait]
impl UsageStore for RedisUsageStore {
    async fn get_budget_policy(
        &self,
        client_id: &str,
    ) -> Result<Option<RuntimeBudgetPolicy>, UsageStoreError> {
        Self::validate_key(client_id, GET_BUDGET_POLICY_OPERATION)?;
        let mut connection = self.connection();
        let serialized = redis::cmd("HGET")
            .arg(BUDGET_POLICIES_KEY)
            .arg(client_id)
            .query_async::<Option<String>>(&mut connection)
            .await
            .map_err(|error| Self::map_redis_error(GET_BUDGET_POLICY_OPERATION, error))?;

        serialized
            .map(|policy| {
                serde_json::from_str(&policy).map_err(|error| UsageStoreError::InvalidData {
                    operation: GET_BUDGET_POLICY_OPERATION,
                    message: error.to_string(),
                })
            })
            .transpose()
    }

    async fn get_usage(&self, key: &str) -> Result<u64, UsageStoreError> {
        match Self::validate_key(key, "get_usage") {
            Ok(()) => {}
            Err(error) => return Err(error),
        }

        let mut connection = self.connection();

        match redis::cmd("GET")
            .arg(key)
            .query_async::<Option<u64>>(&mut connection)
            .await
        {
            Ok(usage) => {
                debug!(operation = "get_usage", "Redis usage operation completed");
                Ok(usage.unwrap_or_default())
            }
            Err(error) => Err(Self::map_redis_error("get_usage", error)),
        }
    }

    async fn increment_usage(
        &self,
        key: &str,
        amount: u64,
        expires_at: u64,
    ) -> Result<u64, UsageStoreError> {
        Self::validate_key(key, INCREMENT_USAGE_OPERATION)?;
        let amount = i64::try_from(amount).map_err(|_| UsageStoreError::InvalidData {
            operation: INCREMENT_USAGE_OPERATION,
            message: "usage increment exceeds Redis integer range".to_owned(),
        })?;
        let expires_at = i64::try_from(expires_at).map_err(|_| UsageStoreError::InvalidData {
            operation: INCREMENT_USAGE_OPERATION,
            message: "usage expiry exceeds Redis integer range".to_owned(),
        })?;

        let mut connection = self.connection();
        let current = redis::Script::new(INCREMENT_USAGE_SCRIPT)
            .key(key)
            .arg(amount)
            .arg(expires_at)
            .invoke_async::<i64>(&mut connection)
            .await
            .map_err(|error| Self::map_redis_error(INCREMENT_USAGE_OPERATION, error))?;

        u64::try_from(current).map_err(|_| UsageStoreError::InvalidData {
            operation: INCREMENT_USAGE_OPERATION,
            message: "usage counter became negative".to_owned(),
        })
    }

    async fn delete_usage(&self, key: &str) -> Result<(), UsageStoreError> {
        match Self::validate_key(key, "delete_usage") {
            Ok(()) => {}
            Err(error) => return Err(error),
        }

        let mut connection = self.connection();

        match redis::cmd("DEL")
            .arg(key)
            .query_async(&mut connection)
            .await
        {
            Ok(()) => {
                debug!(
                    operation = "delete_usage",
                    "Redis usage operation completed"
                );
                Ok(())
            }
            Err(error) => Err(Self::map_redis_error("delete_usage", error)),
        }
    }

    async fn reset_usage(&self, key: &str) -> Result<(), UsageStoreError> {
        match Self::validate_key(key, "reset_usage") {
            Ok(()) => {}
            Err(error) => return Err(error),
        }

        let mut connection = self.connection();

        match redis::cmd("SET")
            .arg(key)
            .arg(0)
            .query_async(&mut connection)
            .await
        {
            Ok(()) => {
                debug!(operation = "reset_usage", "Redis usage operation completed");
                Ok(())
            }
            Err(error) => Err(Self::map_redis_error("reset_usage", error)),
        }
    }

    async fn set_usage(&self, key: &str, amount: u64) -> Result<(), UsageStoreError> {
        match Self::validate_key(key, "set_usage") {
            Ok(()) => {}
            Err(error) => return Err(error),
        }

        let mut connection = self.connection();

        match redis::cmd("SET")
            .arg(key)
            .arg(amount)
            .query_async(&mut connection)
            .await
        {
            Ok(()) => {
                debug!(operation = "set_usage", "Redis usage operation completed");
                Ok(())
            }
            Err(error) => Err(Self::map_redis_error("set_usage", error)),
        }
    }

    async fn replace_budget_policies(
        &self,
        policies: &[RuntimeBudgetPolicy],
    ) -> Result<(), UsageStoreError> {
        let serialized = policies
            .iter()
            .map(|policy| serde_json::to_string(policy).map(|value| (&policy.client_id, value)))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| UsageStoreError::InvalidData {
                operation: REPLACE_BUDGET_POLICIES_OPERATION,
                message: error.to_string(),
            })?;

        let mut pipeline = redis::pipe();
        pipeline.atomic().del(BUDGET_POLICIES_KEY).ignore();
        for (client_id, policy) in serialized {
            pipeline
                .hset(BUDGET_POLICIES_KEY, client_id, policy)
                .ignore();
        }

        let mut connection = self.connection();
        pipeline
            .query_async::<()>(&mut connection)
            .await
            .map_err(|error| Self::map_redis_error(REPLACE_BUDGET_POLICIES_OPERATION, error))?;

        debug!(
            operation = REPLACE_BUDGET_POLICIES_OPERATION,
            policy_count = policies.len(),
            "Redis budget-policy configuration replaced"
        );
        Ok(())
    }

    async fn ping(&self) -> Result<(), UsageStoreError> {
        let mut connection = self.connection();

        match redis::cmd("PING")
            .query_async::<String>(&mut connection)
            .await
        {
            Ok(_) => {
                debug!(operation = "ping", "Redis usage operation completed");
                Ok(())
            }
            Err(error) => Err(Self::map_redis_error("ping", error)),
        }
    }
}

#[async_trait]
impl RateLimitStore for RedisUsageStore {
    async fn admit(&self, counters: &[RateLimitCounter]) -> Result<Admission, UsageStoreError> {
        if counters.is_empty() {
            return Ok(Admission::Accepted);
        }

        let script = redis::Script::new(ADMIT_SCRIPT);
        let mut script = script.prepare_invoke();
        for counter in counters {
            Self::validate_key(&counter.key, ADMIT_OPERATION)?;
            script
                .key(&counter.key)
                .arg(counter.limit)
                .arg(counter.expires_at);
        }

        let mut connection = self.connection();
        let rejected = script
            .invoke_async::<usize>(&mut connection)
            .await
            .map_err(|error| Self::map_redis_error(ADMIT_OPERATION, error))?;

        match rejected {
            0 => Ok(Admission::Accepted),
            index => Ok(Admission::Rejected { index: index - 1 }),
        }
    }
}
