use std::sync::Arc;

use axum::http::{HeaderMap, HeaderValue, header::AUTHORIZATION};
use llm_mesh_gateway::{
    configuration::{
        AuthenticationConfigurationError, RawClientAuthenticationRecord,
        RawClientAuthenticationSnapshot, build_client_identity_snapshot,
    },
    services::{
        ApiKeyAuthenticationService, AuthenticationService, InMemoryClientIdentityProvider,
    },
};
use sha2::{Digest, Sha256};
use uuid::Uuid;

const API_KEY: &str = "llm_mesh_configuration_test_key";
const CLIENT_ID: Uuid = Uuid::from_u128(1);

fn raw_client() -> RawClientAuthenticationRecord {
    RawClientAuthenticationRecord {
        id: CLIENT_ID,
        name: "payments-service".to_owned(),
        client_type: "service".to_owned(),
        status: "active".to_owned(),
        client_api_key_hash: Sha256::digest(API_KEY.as_bytes()).to_vec(),
        expires_at: None,
        revoked_at: None,
    }
}

fn raw_snapshot(
    clients: impl IntoIterator<Item = RawClientAuthenticationRecord>,
) -> RawClientAuthenticationSnapshot {
    RawClientAuthenticationSnapshot {
        clients: clients.into_iter().collect(),
    }
}

#[tokio::test]
async fn builds_an_authentication_snapshot_from_valid_raw_clients() {
    let snapshot = build_client_identity_snapshot(raw_snapshot([raw_client()])).unwrap();
    let service =
        ApiKeyAuthenticationService::new(Arc::new(InMemoryClientIdentityProvider::new(snapshot)));
    let mut headers = HeaderMap::new();
    headers.insert(
        AUTHORIZATION,
        HeaderValue::from_str(&format!("Bearer {API_KEY}")).unwrap(),
    );

    let authenticated = service.authenticate(&headers).await.unwrap();

    assert_eq!(authenticated.id, CLIENT_ID);
    assert_eq!(authenticated.name, "payments-service");
    assert_eq!(authenticated.client_type, "service");
}

#[test]
fn rejects_invalid_api_key_hash_lengths() {
    let mut client = raw_client();
    client.client_api_key_hash = vec![0; 31];

    let error = build_client_identity_snapshot(raw_snapshot([client]))
        .err()
        .unwrap();

    assert!(matches!(
        error,
        AuthenticationConfigurationError::InvalidApiKeyHash {
            client_id: CLIENT_ID,
            ..
        }
    ));
}

#[test]
fn rejects_empty_client_names() {
    let mut client = raw_client();
    client.name = "   ".to_owned();

    let error = build_client_identity_snapshot(raw_snapshot([client]))
        .err()
        .unwrap();

    assert_eq!(
        error,
        AuthenticationConfigurationError::EmptyClientName {
            client_id: CLIENT_ID
        }
    );
}

#[test]
fn rejects_unsupported_client_types() {
    let mut client = raw_client();
    client.client_type = "unknown".to_owned();

    let error = build_client_identity_snapshot(raw_snapshot([client]))
        .err()
        .unwrap();

    assert_eq!(
        error,
        AuthenticationConfigurationError::UnsupportedClientType {
            client_id: CLIENT_ID,
            client_type: "unknown".to_owned(),
        }
    );
}

#[test]
fn rejects_unsupported_client_statuses() {
    let mut client = raw_client();
    client.status = "unknown".to_owned();

    let error = build_client_identity_snapshot(raw_snapshot([client]))
        .err()
        .unwrap();

    assert_eq!(
        error,
        AuthenticationConfigurationError::UnsupportedClientStatus {
            client_id: CLIENT_ID,
            status: "unknown".to_owned(),
        }
    );
}

#[test]
fn rejects_duplicate_client_ids() {
    let first = raw_client();
    let mut second = raw_client();
    second.client_api_key_hash = Sha256::digest(b"different-key").to_vec();

    let error = build_client_identity_snapshot(raw_snapshot([first, second]))
        .err()
        .unwrap();

    assert_eq!(
        error,
        AuthenticationConfigurationError::DuplicateClientId {
            client_id: CLIENT_ID
        }
    );
}

#[test]
fn rejects_duplicate_api_key_hashes() {
    let first = raw_client();
    let mut second = raw_client();
    second.id = Uuid::from_u128(2);

    let error = build_client_identity_snapshot(raw_snapshot([first, second]))
        .err()
        .unwrap();

    assert_eq!(
        error,
        AuthenticationConfigurationError::DuplicateApiKeyHash {
            client_id: Uuid::from_u128(2)
        }
    );
}

#[test]
fn accepts_an_empty_initial_configuration() {
    assert!(build_client_identity_snapshot(RawClientAuthenticationSnapshot::default()).is_ok());
}
