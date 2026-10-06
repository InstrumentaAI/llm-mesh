use std::{
    collections::HashSet,
    sync::{Arc, atomic::Ordering},
};

use async_trait::async_trait;
use axum::http::{HeaderMap, header::AUTHORIZATION};
use sha2::{Digest, Sha256};

use super::ds::{
    AuthenticatedClient, AuthenticationError, ClientApiKeyHash, ClientApiKeyHashError,
    ClientAuthenticationRecord, ClientIdentitySnapshot, ClientIdentitySnapshotError, ClientStatus,
    InMemoryClientIdentityProvider, RawClientAuthenticationSnapshot,
};

/**
Defines the authentication boundary used by data-plane middleware.

Implementations receive request headers and return a verified client identity or a generic
authentication failure.
*/
#[async_trait]
pub trait AuthenticationService: Send + Sync {
    /**
    Authenticates one data-plane request from its HTTP headers.

    The returned identity is safe to attach to request extensions for downstream services.
    */
    async fn authenticate(
        &self,
        headers: &HeaderMap,
    ) -> Result<AuthenticatedClient, AuthenticationError>;
}

/**
Supplies the current immutable client identity snapshot.

This trait keeps the authentication service independent of how snapshots are loaded, validated,
and replaced.
*/
pub trait ClientIdentityProvider: Send + Sync {
    /**
    Returns an owned reference to the snapshot active at the time of the call.

    A later replacement does not change the snapshot held by the current request.
    */
    fn current_identities(&self) -> Arc<ClientIdentitySnapshot>;
}

/**
Publishes a complete validated client identity snapshot.

Configuration loading depends on this boundary instead of the concrete in-memory provider. A
candidate snapshot is published only after authentication validation succeeds.
*/
pub trait ClientIdentitySnapshotPublisher: Send + Sync {
    /**
    Atomically makes a validated snapshot active for new authentication requests.

    Requests that already loaded the previous snapshot continue using their existing `Arc`.
    */
    fn publish(&self, snapshot: ClientIdentitySnapshot);
}

/**
Provides constructors for the fixed-size runtime representation of an API-key hash.

Plaintext request keys are hashed before they are used for an in-memory lookup.
*/
impl ClientApiKeyHash {
    /**
    Hashes a plaintext client API key with SHA-256.

    The resulting 32-byte value can be compared with hashes loaded into the identity snapshot.
    */
    pub fn from_api_key(api_key: &str) -> Self {
        Self(Sha256::digest(api_key.as_bytes()).into())
    }
}

/**
Converts variable-length bytes from a storage boundary into a fixed-size API-key hash.

The conversion rejects values whose length does not match the 32-byte SHA-256 output size.
*/
impl TryFrom<Vec<u8>> for ClientApiKeyHash {
    type Error = ClientApiKeyHashError;

    /**
    Validates the stored byte length and constructs the runtime hash value.

    The bytes are not hashed again because PostgreSQL already stores the SHA-256 result.
    */
    fn try_from(bytes: Vec<u8>) -> Result<Self, Self::Error> {
        let actual = bytes.len();
        let hash = bytes
            .try_into()
            .map_err(|_| ClientApiKeyHashError::InvalidLength { actual })?;

        Ok(Self(hash))
    }
}

/**
Creates the downstream identity from a validated authentication record.

Lifecycle fields and credential information intentionally remain in the authentication layer.
*/
impl From<&ClientAuthenticationRecord> for AuthenticatedClient {
    /**
    Copies the client identifier, name, and type into the downstream identity.

    No API-key hash, expiry, or revocation data is included.
    */
    fn from(record: &ClientAuthenticationRecord) -> Self {
        Self {
            id: record.id,
            name: record.name.clone(),
            client_type: record.client_type.clone(),
        }
    }
}

/**
Provides construction and lookup operations for an immutable client identity snapshot.

Mutation is performed by building a new snapshot and atomically replacing the active one.
*/
impl ClientIdentitySnapshot {
    /**
    Creates a snapshot from API-key hashes and validated client records.

    Callers must validate duplicate hashes before invoking this constructor.
    */
    pub fn new(
        clients: impl IntoIterator<Item = (ClientApiKeyHash, ClientAuthenticationRecord)>,
    ) -> Self {
        Self {
            clients_by_api_key_hash: clients.into_iter().collect(),
        }
    }

    /**
    Finds the client associated with a presented API-key hash.

    The returned record is borrowed from the immutable snapshot held by the request.
    */
    pub(super) fn client_for_hash(
        &self,
        hash: &ClientApiKeyHash,
    ) -> Option<&ClientAuthenticationRecord> {
        self.clients_by_api_key_hash.get(hash)
    }
}

/**
Provides creation and atomic replacement operations for the in-memory snapshot holder.

Reads and writes use `ArcSwap`, allowing requests to retain an older snapshot safely.
*/
impl InMemoryClientIdentityProvider {
    /**
    Creates the provider with its initial client identity snapshot.

    Production startup will supply a validated PostgreSQL-backed snapshot before serving traffic.
    */
    pub fn new(snapshot: ClientIdentitySnapshot) -> Self {
        Self {
            current: arc_swap::ArcSwap::from_pointee(snapshot),
            has_published: false.into(),
        }
    }

    /// Returns whether a validated snapshot has been published at least once.
    pub fn is_ready(&self) -> bool {
        self.has_published.load(Ordering::Acquire)
    }

    /**
    Atomically replaces the active snapshot.

    Requests that already loaded the previous `Arc` continue using it until they complete.
    */
    pub fn replace(&self, snapshot: ClientIdentitySnapshot) {
        self.current.store(Arc::new(snapshot));
        self.has_published.store(true, Ordering::Release);
    }
}

/**
Exposes the `ArcSwap`-backed snapshot through the authentication provider boundary.

Each call clones the current `Arc` rather than cloning the snapshot contents.
*/
impl ClientIdentityProvider for InMemoryClientIdentityProvider {
    /**
    Loads the currently active client identity snapshot.

    The returned `Arc` remains valid after the configuration worker publishes a replacement.
    */
    fn current_identities(&self) -> Arc<ClientIdentitySnapshot> {
        self.current.load_full()
    }
}

/**
Publishes validated snapshots through the `ArcSwap`-backed identity provider.

The implementation delegates to the same atomic replacement used by direct provider updates.
*/
impl ClientIdentitySnapshotPublisher for InMemoryClientIdentityProvider {
    /**
    Replaces the active snapshot without modifying snapshots held by in-flight requests.
    */
    fn publish(&self, snapshot: ClientIdentitySnapshot) {
        self.replace(snapshot);
    }
}

/**
Extracts exactly one bearer token from the `Authorization` header.

Missing headers, multiple values, invalid text, incorrect schemes, empty tokens, and additional
parts are all returned as the same generic authentication failure.
*/
pub(super) fn bearer_token(headers: &HeaderMap) -> Result<&str, AuthenticationError> {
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

/**
Validates raw client data and builds the complete authentication snapshot.

The complete candidate is rejected when any client is invalid. The caller can therefore retain
the current last-known-good snapshot instead of publishing partial configuration.
*/
pub fn build_client_identity_snapshot(
    raw: RawClientAuthenticationSnapshot,
) -> Result<ClientIdentitySnapshot, ClientIdentitySnapshotError> {
    let mut client_ids = HashSet::with_capacity(raw.clients.len());
    let mut api_key_hashes = HashSet::with_capacity(raw.clients.len());
    let mut clients = Vec::with_capacity(raw.clients.len());

    for raw_client in raw.clients {
        if !client_ids.insert(raw_client.id) {
            return Err(ClientIdentitySnapshotError::DuplicateClientId {
                client_id: raw_client.id,
            });
        }

        if raw_client.name.trim().is_empty() {
            return Err(ClientIdentitySnapshotError::EmptyClientName {
                client_id: raw_client.id,
            });
        }

        if !matches!(
            raw_client.client_type.as_str(),
            "service" | "user" | "automation"
        ) {
            return Err(ClientIdentitySnapshotError::UnsupportedClientType {
                client_id: raw_client.id,
                client_type: raw_client.client_type,
            });
        }

        let status = match raw_client.status.as_str() {
            "active" => ClientStatus::Active,
            "disabled" => ClientStatus::Disabled,
            _ => {
                return Err(ClientIdentitySnapshotError::UnsupportedClientStatus {
                    client_id: raw_client.id,
                    status: raw_client.status,
                });
            }
        };

        let api_key_hash =
            ClientApiKeyHash::try_from(raw_client.client_api_key_hash).map_err(|source| {
                ClientIdentitySnapshotError::InvalidApiKeyHash {
                    client_id: raw_client.id,
                    source,
                }
            })?;

        if !api_key_hashes.insert(api_key_hash) {
            return Err(ClientIdentitySnapshotError::DuplicateApiKeyHash {
                client_id: raw_client.id,
            });
        }

        clients.push((
            api_key_hash,
            ClientAuthenticationRecord {
                id: raw_client.id,
                name: raw_client.name,
                client_type: raw_client.client_type,
                status,
                expires_at: raw_client.expires_at,
                revoked_at: raw_client.revoked_at,
            },
        ));
    }

    Ok(ClientIdentitySnapshot::new(clients))
}

#[cfg(test)]
mod tests;
