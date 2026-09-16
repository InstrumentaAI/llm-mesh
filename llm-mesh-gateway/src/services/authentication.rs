use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
    time::SystemTime,
};

use async_trait::async_trait;
use axum::http::{HeaderMap, header::AUTHORIZATION};
use sha2::{Digest, Sha256};
use thiserror::Error;
use uuid::Uuid;

/// The fixed-length SHA-256 hash stored for a client API key.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ClientApiKeyHash([u8; 32]);

impl ClientApiKeyHash {
    /// Hashes a plaintext client API key for lookup in an identity snapshot.
    pub fn from_api_key(api_key: &str) -> Self {
        Self(Sha256::digest(api_key.as_bytes()).into())
    }
}

/// Invalid client API-key hash data loaded through a storage boundary.
#[derive(Debug, Error, Eq, PartialEq)]
pub enum ClientApiKeyHashError {
    #[error("client API key hash must contain exactly 32 bytes, received {actual}")]
    InvalidLength { actual: usize },
}

impl TryFrom<Vec<u8>> for ClientApiKeyHash {
    type Error = ClientApiKeyHashError;

    fn try_from(bytes: Vec<u8>) -> Result<Self, Self::Error> {
        let actual = bytes.len();
        let hash = bytes
            .try_into()
            .map_err(|_| ClientApiKeyHashError::InvalidLength { actual })?;

        Ok(Self(hash))
    }
}

/// Whether a configured client is permitted to authenticate.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClientStatus {
    Active,
    Disabled,
}

/// Client authentication data loaded from PostgreSQL and stored in the in-memory snapshot.
///
/// For example, one snapshot entry maps a stored API-key hash to this record:
///
/// ```text
/// ClientApiKeyHash(...)
///     -> ClientAuthenticationRecord {
///            id: 550e8400-e29b-41d4-a716-446655440000,
///            name: "payments-service",
///            client_type: "service",
///            status: Active,
///            expires_at: None,
///            revoked_at: None,
///        }
/// ```
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClientAuthenticationRecord {
    pub id: Uuid,
    pub name: String,
    pub client_type: String,
    pub status: ClientStatus,
    pub expires_at: Option<SystemTime>,
    pub revoked_at: Option<SystemTime>,
}

/// Client identity shared with downstream request processing after successful authentication.
///
/// For example, after the API key above is validated, middleware attaches this identity to the
/// request for policy, usage, budget, and audit processing:
///
/// ```text
/// AuthenticatedClient {
///     id: 550e8400-e29b-41d4-a716-446655440000,
///     name: "payments-service",
///     client_type: "service",
/// }
/// ```
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuthenticatedClient {
    pub id: Uuid,
    pub name: String,
    pub client_type: String,
}

impl From<&ClientAuthenticationRecord> for AuthenticatedClient {
    fn from(record: &ClientAuthenticationRecord) -> Self {
        Self {
            id: record.id,
            name: record.name.clone(),
            client_type: record.client_type.clone(),
        }
    }
}

/// Immutable client identities consumed by the data-plane authentication path.
#[derive(Default)]
pub struct ClientIdentitySnapshot {
    clients_by_api_key_hash: HashMap<ClientApiKeyHash, ClientAuthenticationRecord>,
}

impl ClientIdentitySnapshot {
    /// Creates a snapshot from API-key hashes and compact client records.
    pub fn new(
        clients: impl IntoIterator<Item = (ClientApiKeyHash, ClientAuthenticationRecord)>,
    ) -> Self {
        Self {
            clients_by_api_key_hash: clients.into_iter().collect(),
        }
    }

    fn client_for_hash(&self, hash: &ClientApiKeyHash) -> Option<&ClientAuthenticationRecord> {
        self.clients_by_api_key_hash.get(hash)
    }
}

/// Supplies the current immutable identity snapshot to authentication services.
pub trait ClientIdentityProvider: Send + Sync {
    fn current_identities(&self) -> Arc<ClientIdentitySnapshot>;
}

/// Holds the current immutable client-identity snapshot in memory.
///
/// The configuration worker replaces this snapshot after loading and validating client records
/// from PostgreSQL. Authentication requests read the snapshot without querying PostgreSQL.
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
        let hash = ClientApiKeyHash::from_api_key(token);
        let identities = self.identity_provider.current_identities();
        let client = identities
            .client_for_hash(&hash)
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
