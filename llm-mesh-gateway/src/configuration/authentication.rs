use std::{collections::HashSet, time::SystemTime};

use thiserror::Error;
use uuid::Uuid;

use crate::services::{
    ClientApiKeyHash, ClientApiKeyHashError, ClientAuthenticationRecord, ClientIdentitySnapshot,
    ClientStatus,
};

/// Unvalidated client authentication fields returned by the configuration source.
///
/// The configuration loader validates and converts these values into a
/// `ClientAuthenticationRecord` before publishing a new in-memory snapshot.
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

/// Complete unvalidated authentication configuration loaded from PostgreSQL.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RawClientAuthenticationSnapshot {
    pub clients: Vec<RawClientAuthenticationRecord>,
}

/// Failures that prevent a raw authentication configuration from being published.
#[derive(Debug, Error, Eq, PartialEq)]
pub enum AuthenticationConfigurationError {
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

/// Validates raw client data and builds the complete authentication snapshot.
///
/// The caller must publish the returned snapshot only after this function succeeds. Any error
/// rejects the complete candidate configuration so the current in-memory snapshot can be kept.
pub fn build_client_identity_snapshot(
    raw: RawClientAuthenticationSnapshot,
) -> Result<ClientIdentitySnapshot, AuthenticationConfigurationError> {
    let mut client_ids = HashSet::with_capacity(raw.clients.len());
    let mut api_key_hashes = HashSet::with_capacity(raw.clients.len());
    let mut clients = Vec::with_capacity(raw.clients.len());

    for raw_client in raw.clients {
        if !client_ids.insert(raw_client.id) {
            return Err(AuthenticationConfigurationError::DuplicateClientId {
                client_id: raw_client.id,
            });
        }

        if raw_client.name.trim().is_empty() {
            return Err(AuthenticationConfigurationError::EmptyClientName {
                client_id: raw_client.id,
            });
        }

        if !matches!(
            raw_client.client_type.as_str(),
            "service" | "user" | "automation"
        ) {
            return Err(AuthenticationConfigurationError::UnsupportedClientType {
                client_id: raw_client.id,
                client_type: raw_client.client_type,
            });
        }

        let status = match raw_client.status.as_str() {
            "active" => ClientStatus::Active,
            "disabled" => ClientStatus::Disabled,
            _ => {
                return Err(AuthenticationConfigurationError::UnsupportedClientStatus {
                    client_id: raw_client.id,
                    status: raw_client.status,
                });
            }
        };

        let api_key_hash =
            ClientApiKeyHash::try_from(raw_client.client_api_key_hash).map_err(|source| {
                AuthenticationConfigurationError::InvalidApiKeyHash {
                    client_id: raw_client.id,
                    source,
                }
            })?;

        if !api_key_hashes.insert(api_key_hash) {
            return Err(AuthenticationConfigurationError::DuplicateApiKeyHash {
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
