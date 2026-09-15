use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
    time::SystemTime,
};

use async_trait::async_trait;
use axum::http::{HeaderMap, header::AUTHORIZATION};
use sha2::{Digest, Sha256};
use thiserror::Error;

/// The fixed-length digest stored for a client API key.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ClientApiKeyDigest([u8; 32]);

impl ClientApiKeyDigest {
    /// Hashes a plaintext client API key for lookup in an identity snapshot.
    pub fn from_api_key(api_key: &str) -> Self {
        Self(Sha256::digest(api_key.as_bytes()).into())
    }

    /// Constructs a digest loaded from durable storage.
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// Returns the digest bytes used by the storage boundary.
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

/// Whether a configured client is permitted to authenticate.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClientStatus {
    Active,
    Disabled,
}

/// Compact client data retained in the authentication snapshot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClientAuthenticationRecord {
    pub id: String,
    pub name: String,
    pub client_type: String,
    pub status: ClientStatus,
    pub expires_at: Option<SystemTime>,
    pub revoked_at: Option<SystemTime>,
}

/// Verified identity made available to downstream request processing.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuthenticatedClient {
    pub id: String,
    pub name: String,
    pub client_type: String,
}

impl From<&ClientAuthenticationRecord> for AuthenticatedClient {
    fn from(record: &ClientAuthenticationRecord) -> Self {
        Self {
            id: record.id.clone(),
            name: record.name.clone(),
            client_type: record.client_type.clone(),
        }
    }
}

/// Immutable client identities consumed by the data-plane authentication path.
#[derive(Default)]
pub struct ClientIdentitySnapshot {
    clients_by_api_key: HashMap<ClientApiKeyDigest, ClientAuthenticationRecord>,
}

impl ClientIdentitySnapshot {
    /// Creates a snapshot from API-key digests and compact client records.
    pub fn new(
        clients: impl IntoIterator<Item = (ClientApiKeyDigest, ClientAuthenticationRecord)>,
    ) -> Self {
        Self {
            clients_by_api_key: clients.into_iter().collect(),
        }
    }

    fn client_for_digest(
        &self,
        digest: &ClientApiKeyDigest,
    ) -> Option<&ClientAuthenticationRecord> {
        self.clients_by_api_key.get(digest)
    }
}

/// Supplies the current immutable identity snapshot to authentication services.
pub trait ClientIdentityProvider: Send + Sync {
    fn current_identities(&self) -> Arc<ClientIdentitySnapshot>;
}

/// In-process snapshot provider used until the configuration worker is added.
pub struct InMemoryClientIdentityProvider {
    current: RwLock<Arc<ClientIdentitySnapshot>>,
}

impl InMemoryClientIdentityProvider {
    pub fn new(snapshot: ClientIdentitySnapshot) -> Self {
        Self {
            current: RwLock::new(Arc::new(snapshot)),
        }
    }

    /// Replaces the active snapshot while in-flight requests retain the old one.
    pub fn replace(&self, snapshot: ClientIdentitySnapshot) {
        let mut current = self
            .current
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *current = Arc::new(snapshot);
    }
}

impl ClientIdentityProvider for InMemoryClientIdentityProvider {
    fn current_identities(&self) -> Arc<ClientIdentitySnapshot> {
        self.current
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }
}

/// Failures produced while authenticating a data-plane caller.
#[derive(Debug, Error)]
pub enum AuthenticationError {
    #[error("authentication credentials are missing or invalid")]
    InvalidCredentials,
}

/// Defines how the gateway authenticates a data-plane caller.
#[async_trait]
pub trait AuthenticationService: Send + Sync {
    async fn authenticate(
        &self,
        headers: &HeaderMap,
    ) -> Result<AuthenticatedClient, AuthenticationError>;
}

/// Validates bearer API keys against the current in-memory identity snapshot.
pub struct ApiKeyAuthenticationService {
    identity_provider: Arc<dyn ClientIdentityProvider>,
}

impl ApiKeyAuthenticationService {
    pub fn new(identity_provider: Arc<dyn ClientIdentityProvider>) -> Self {
        Self { identity_provider }
    }

    fn bearer_token(headers: &HeaderMap) -> Result<&str, AuthenticationError> {
        let mut authorization_values = headers.get_all(AUTHORIZATION).iter();
        let authorization = authorization_values
            .next()
            .ok_or(AuthenticationError::InvalidCredentials)?;

        if authorization_values.next().is_some() {
            return Err(AuthenticationError::InvalidCredentials);
        }

        let authorization = authorization
            .to_str()
            .map_err(|_| AuthenticationError::InvalidCredentials)?;
        let mut parts = authorization.split_whitespace();
        let scheme = parts
            .next()
            .ok_or(AuthenticationError::InvalidCredentials)?;
        let token = parts
            .next()
            .ok_or(AuthenticationError::InvalidCredentials)?;

        if !scheme.eq_ignore_ascii_case("bearer") || token.is_empty() || parts.next().is_some() {
            return Err(AuthenticationError::InvalidCredentials);
        }

        Ok(token)
    }
}

#[async_trait]
impl AuthenticationService for ApiKeyAuthenticationService {
    async fn authenticate(
        &self,
        headers: &HeaderMap,
    ) -> Result<AuthenticatedClient, AuthenticationError> {
        let token = Self::bearer_token(headers)?;
        let digest = ClientApiKeyDigest::from_api_key(token);
        let identities = self.identity_provider.current_identities();
        let client = identities
            .client_for_digest(&digest)
            .ok_or(AuthenticationError::InvalidCredentials)?;
        let now = SystemTime::now();

        if client.status != ClientStatus::Active
            || client.revoked_at.is_some()
            || client
                .expires_at
                .is_some_and(|expires_at| expires_at <= now)
        {
            return Err(AuthenticationError::InvalidCredentials);
        }

        Ok(client.into())
    }
}

/// Creates a fail-closed authentication service with no configured clients.
pub fn default_authentication_service() -> Arc<dyn AuthenticationService> {
    let identity_provider = Arc::new(InMemoryClientIdentityProvider::new(
        ClientIdentitySnapshot::default(),
    ));
    Arc::new(ApiKeyAuthenticationService::new(identity_provider))
}
