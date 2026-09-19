use std::{sync::Arc, time::SystemTime};

use async_trait::async_trait;
use axum::http::HeaderMap;

use super::{
    ds::{
        ApiKeyAuthenticationService, AuthenticatedClient, AuthenticationError, ClientApiKeyHash,
        ClientIdentitySnapshot, ClientStatus, InMemoryClientIdentityProvider,
    },
    utils::{AuthenticationService, ClientIdentityProvider, bearer_token},
};

/**
Constructs the concrete authentication service with a client identity provider.

The provider is injected so request authentication remains independent of PostgreSQL and the
configuration worker.
*/
impl ApiKeyAuthenticationService {
    /**
    Creates an API-key authentication service backed by the supplied identity provider.

    Every authentication attempt reads the provider's current immutable snapshot.
    */
    pub fn new(identity_provider: Arc<dyn ClientIdentityProvider>) -> Self {
        Self { identity_provider }
    }
}

/**
Implements data-plane authentication with bearer API keys.

The implementation parses the header, hashes the key, finds the client in the current snapshot,
and rejects clients that are missing, disabled, expired, or revoked.
*/
#[async_trait]
impl AuthenticationService for ApiKeyAuthenticationService {
    /**
    Authenticates one request from its HTTP headers.

    A successful result contains only the verified client identity. Credential material and the
    stored API-key hash are not passed downstream.
    */
    async fn authenticate(
        &self,
        headers: &HeaderMap,
    ) -> Result<AuthenticatedClient, AuthenticationError> {
        let token = bearer_token(headers)?;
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

/**
Creates a fail-closed authentication service with an empty client snapshot.

It is the default until a configuration worker loads and publishes validated clients. Because the
snapshot is empty, every data-plane credential is rejected.
*/
pub fn default_authentication_service() -> Arc<dyn AuthenticationService> {
    let identity_provider = Arc::new(InMemoryClientIdentityProvider::new(
        ClientIdentitySnapshot::default(),
    ));
    Arc::new(ApiKeyAuthenticationService::new(identity_provider))
}
