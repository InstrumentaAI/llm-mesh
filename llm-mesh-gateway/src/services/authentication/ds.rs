use std::{
    collections::HashMap,
    sync::{Arc, atomic::AtomicBool},
    time::SystemTime,
};

use arc_swap::ArcSwap;
use thiserror::Error;
use uuid::Uuid;

use super::utils::ClientIdentityProvider;

/**
Fixed-length SHA-256 hash of a client API key.

It is the key in the in-memory client identity map. The plaintext API key is never stored in the
snapshot.

```text
"llm_mesh_client_key" -> SHA-256 -> ClientApiKeyHash([32 bytes])
```
*/
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ClientApiKeyHash(pub(super) [u8; 32]);

/// Whether a configured client is allowed to authenticate.
///
/// Disabled clients remain in the snapshot but are rejected by the authentication service.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClientStatus {
    Active,
    Disabled,
}

/**
Validated client data stored in the in-memory authentication snapshot.

The authentication service checks the lifecycle fields before creating an `AuthenticatedClient`.

```text
ClientAuthenticationRecord {
    id: 550e8400-e29b-41d4-a716-446655440000,
    name: "payments-service",
    client_type: "service",
    status: Active,
    expires_at: None,
    revoked_at: None,
}
```
*/
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClientAuthenticationRecord {
    pub id: Uuid,
    pub name: String,
    pub client_type: String,
    pub status: ClientStatus,
    pub expires_at: Option<SystemTime>,
    pub revoked_at: Option<SystemTime>,
}

/**
Verified client identity shared with downstream request processing.

Middleware attaches it to the request so policy, usage, budget, and audit processing receive the
client identity without receiving credential data.

```text
AuthenticatedClient {
    id: 550e8400-e29b-41d4-a716-446655440000,
    name: "payments-service",
    client_type: "service",
}
```
*/
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuthenticatedClient {
    pub id: Uuid,
    pub name: String,
    pub client_type: String,
}

/**
Complete immutable client identity map used by authentication requests.

A candidate is published only after every client is validated. An in-flight request retains the
snapshot it started with when a newer snapshot is published.

```text
ClientIdentitySnapshot {
    hash_for_client_a -> ClientAuthenticationRecord A,
    hash_for_client_b -> ClientAuthenticationRecord B,
}
```
*/
#[derive(Default)]
pub struct ClientIdentitySnapshot {
    pub(super) clients_by_api_key_hash: HashMap<ClientApiKeyHash, ClientAuthenticationRecord>,
}

/**
Unvalidated authentication fields loaded for one client.

A PostgreSQL source populates this type from the `clients` table. The authentication snapshot
builder validates it before the values can reach the request path.

```text
RawClientAuthenticationRecord {
    id: 550e8400-e29b-41d4-a716-446655440000,
    name: "payments-service",
    client_type: "service",
    status: "active",
    client_api_key_hash: [32 bytes from BYTEA],
    expires_at: None,
    revoked_at: None,
}
```
*/
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RawClientAuthenticationRecord {
    pub id: Uuid,
    pub name: String,
    pub client_type: String,
    pub status: String,
    pub client_api_key_hash: Vec<u8>,
    pub expires_at: Option<SystemTime>,
    pub revoked_at: Option<SystemTime>,
}

/**
Complete unvalidated set of client records returned by one PostgreSQL load.

The snapshot builder accepts or rejects the collection as one unit, preventing partial
authentication configuration from being published.

```text
RawClientAuthenticationSnapshot {
    clients: [raw_client_a, raw_client_b],
}
```
*/
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RawClientAuthenticationSnapshot {
    pub clients: Vec<RawClientAuthenticationRecord>,
}

/**
Atomic holder for the active client identity snapshot.

The configuration worker replaces the snapshot after a successful load and validation.
Authentication requests read it without querying PostgreSQL or acquiring an `RwLock`.

```text
InMemoryClientIdentityProvider {
    current: ArcSwap(ClientIdentitySnapshot N),
}
```
*/
pub struct InMemoryClientIdentityProvider {
    pub(super) current: ArcSwap<ClientIdentitySnapshot>,
    pub(super) has_published: AtomicBool,
}

/**
Bearer API-key authentication service used by the data-plane middleware.

It hashes the presented key, looks up the client in the active snapshot, validates the lifecycle
fields, and returns an `AuthenticatedClient` for downstream processing.

```text
Authorization: Bearer <client-key>
    -> ApiKeyAuthenticationService
    -> AuthenticatedClient or AuthenticationError
```
*/
pub struct ApiKeyAuthenticationService {
    pub(super) identity_provider: Arc<dyn ClientIdentityProvider>,
}

/// Invalid client API-key hash data loaded through a storage boundary.
#[derive(Debug, Error, Eq, PartialEq)]
pub enum ClientApiKeyHashError {
    #[error("client API key hash must contain exactly 32 bytes, received {actual}")]
    InvalidLength { actual: usize },
}

/// Failures that prevent a candidate client identity snapshot from being published.
#[derive(Debug, Error, Eq, PartialEq)]
pub enum ClientIdentitySnapshotError {
    #[error("client {client_id} has an empty name")]
    EmptyClientName { client_id: Uuid },
    #[error("client {client_id} has unsupported type '{client_type}'")]
    UnsupportedClientType {
        client_id: Uuid,
        client_type: String,
    },
    #[error("client {client_id} has unsupported status '{status}'")]
    UnsupportedClientStatus { client_id: Uuid, status: String },
    #[error("client {client_id} has an invalid API-key hash: {source}")]
    InvalidApiKeyHash {
        client_id: Uuid,
        #[source]
        source: ClientApiKeyHashError,
    },
    #[error("client UUID {client_id} appears more than once")]
    DuplicateClientId { client_id: Uuid },
    #[error("client {client_id} uses an API-key hash already assigned to another client")]
    DuplicateApiKeyHash { client_id: Uuid },
}

/// Failures produced while authenticating a data-plane caller.
#[derive(Debug, Error)]
pub enum AuthenticationError {
    #[error("authentication credentials are missing or invalid")]
    InvalidCredentials,
}
