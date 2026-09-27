use std::sync::Arc;

use async_trait::async_trait;

use crate::services::{
    ClientIdentitySnapshotPublisher, RawClientAuthenticationRecord,
    RawClientAuthenticationSnapshot, build_client_identity_snapshot,
};
use crate::stores::{ConfigurationStore, StoredClientAuthenticationRecord};

use super::{ConfigurationLoader, ConfigurationLoaderError, ConfigurationSourceError};

/**
Loads the complete raw client authentication configuration from an external source.

For example, the PostgreSQL implementation reads client rows and returns their stored API-key
hash bytes without applying authentication-domain validation.
*/
#[async_trait]
pub trait ClientAuthenticationSource: Send + Sync {
    /**
    Loads all client authentication rows as one candidate snapshot.

    A source failure returns no partial snapshot, allowing the active configuration to remain
    unchanged.
    */
    async fn load_clients(
        &self,
    ) -> Result<RawClientAuthenticationSnapshot, ConfigurationSourceError>;
}

/**
Loads and publishes the authentication configuration domain.

For example, it reads raw clients from PostgreSQL, asks the authentication service to validate
and build a snapshot, and atomically publishes that snapshot for new requests.
*/
pub struct AuthenticationConfigurationLoader {
    source: Arc<dyn ClientAuthenticationSource>,
    publisher: Arc<dyn ClientIdentitySnapshotPublisher>,
}

struct StoreBackedClientAuthenticationSource {
    store: Arc<dyn ConfigurationStore>,
}

impl StoreBackedClientAuthenticationSource {
    fn new(store: Arc<dyn ConfigurationStore>) -> Self {
        Self { store }
    }
}

impl From<StoredClientAuthenticationRecord> for RawClientAuthenticationRecord {
    fn from(record: StoredClientAuthenticationRecord) -> Self {
        Self {
            id: record.id,
            name: record.name,
            client_type: record.client_type,
            status: record.status,
            client_api_key_hash: record.client_api_key_hash,
            expires_at: record.expires_at,
            revoked_at: record.revoked_at,
        }
    }
}

#[async_trait]
impl ClientAuthenticationSource for StoreBackedClientAuthenticationSource {
    async fn load_clients(
        &self,
    ) -> Result<RawClientAuthenticationSnapshot, ConfigurationSourceError> {
        let clients = self.store.list_clients().await?;
        Ok(RawClientAuthenticationSnapshot {
            clients: clients.into_iter().map(Into::into).collect(),
        })
    }
}

/**
Provides construction and loading behavior for authentication configuration.

Scheduling is intentionally absent here. `ConfigurationManager` decides when all registered
configuration domains are loaded.
*/
impl AuthenticationConfigurationLoader {
    /**
    Creates an authentication loader from its storage source and snapshot publisher.

    For example, production supplies a PostgreSQL source and the `ArcSwap`-backed identity
    provider used by authentication middleware.
    */
    pub fn new(
        source: Arc<dyn ClientAuthenticationSource>,
        publisher: Arc<dyn ClientIdentitySnapshotPublisher>,
    ) -> Self {
        Self { source, publisher }
    }

    /// Creates an authentication loader backed by durable configuration storage.
    pub fn from_store(
        store: Arc<dyn ConfigurationStore>,
        publisher: Arc<dyn ClientIdentitySnapshotPublisher>,
    ) -> Self {
        Self::new(
            Arc::new(StoreBackedClientAuthenticationSource::new(store)),
            publisher,
        )
    }
}

/**
Connects authentication-specific loading to the shared configuration-loader interface.

Source and validation failures occur before publication, preserving the current snapshot.
*/
#[async_trait]
impl ConfigurationLoader for AuthenticationConfigurationLoader {
    /** Returns the name used for readiness diagnostics and reload logs. */
    fn name(&self) -> &'static str {
        "authentication"
    }

    /** Loads, validates, and publishes one complete client identity snapshot. */
    async fn load(&self) -> Result<(), ConfigurationLoaderError> {
        let raw = self.source.load_clients().await?;
        let snapshot = build_client_identity_snapshot(raw)?;
        self.publisher.publish(snapshot);
        Ok(())
    }
}
