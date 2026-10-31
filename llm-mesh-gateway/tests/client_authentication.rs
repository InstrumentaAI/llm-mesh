use std::{
    sync::Arc,
    time::{Duration, SystemTime},
};

use async_trait::async_trait;
use axum::{
    body::{Body, to_bytes},
    http::{HeaderMap, HeaderValue, Request, StatusCode, header::AUTHORIZATION},
};
use llm_mesh_gateway::{
    app_state::AppState,
    providers::ProviderRegistry,
    routes::router,
    services::{
        ApiKeyAuthenticationService, AuthenticationService, ClientApiKeyHash,
        ClientApiKeyHashError, ClientAuthenticationRecord, ClientIdentityProvider,
        ClientIdentitySnapshot, ClientStatus, InMemoryClientIdentityProvider, RequestLimitContext,
        RequestLimitError, UsageLimitService, default_policy_service,
    },
};
use serde_json::Value;
use tower::ServiceExt;
use uuid::Uuid;

const VALID_API_KEY: &str = "llm_mesh_valid_test_key";
const CLIENT_ID: Uuid = Uuid::from_u128(1);

struct TestUsageLimitService;

#[async_trait]
impl UsageLimitService for TestUsageLimitService {
    async fn validate_limits(
        &self,
        _client_id: Uuid,
    ) -> Result<Option<RequestLimitContext>, RequestLimitError> {
        Ok(None)
    }

    async fn update_usage(
        &self,
        _context: &RequestLimitContext,
        _tokens: u64,
    ) -> Result<(), RequestLimitError> {
        Ok(())
    }

    async fn check_readiness(&self) -> Result<(), RequestLimitError> {
        Ok(())
    }
}

fn client(status: ClientStatus) -> ClientAuthenticationRecord {
    ClientAuthenticationRecord {
        id: CLIENT_ID,
        name: "payments-service".to_owned(),
        client_type: "service".to_owned(),
        status,
        expires_at: None,
        revoked_at: None,
    }
}

fn authentication_service(
    api_key: &str,
    record: ClientAuthenticationRecord,
) -> ApiKeyAuthenticationService {
    let snapshot = ClientIdentitySnapshot::new([(ClientApiKeyHash::from_api_key(api_key), record)]);
    ApiKeyAuthenticationService::new(Arc::new(InMemoryClientIdentityProvider::new(snapshot)))
}

fn app(authentication_service: Arc<dyn AuthenticationService>) -> axum::Router {
    router(AppState::new(
        authentication_service,
        default_policy_service(),
        Arc::new(TestUsageLimitService),
        Arc::new(ProviderRegistry::default()),
    ))
}

fn bearer_headers(api_key: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(
        AUTHORIZATION,
        HeaderValue::from_str(&format!("Bearer {api_key}")).unwrap(),
    );
    headers
}

#[tokio::test]
async fn authenticates_an_active_client_and_returns_its_identity() {
    let service = authentication_service(VALID_API_KEY, client(ClientStatus::Active));

    let authenticated = service
        .authenticate(&bearer_headers(VALID_API_KEY))
        .await
        .unwrap();

    assert_eq!(authenticated.id, CLIENT_ID);
    assert_eq!(authenticated.name, "payments-service");
    assert_eq!(authenticated.client_type, "service");
}

#[test]
fn validates_api_key_hashes_loaded_from_storage() {
    assert!(ClientApiKeyHash::try_from(vec![7; 32]).is_ok());
    assert_eq!(
        ClientApiKeyHash::try_from(vec![7; 31]).unwrap_err(),
        ClientApiKeyHashError::InvalidLength { actual: 31 }
    );
}

#[tokio::test]
async fn atomically_replaces_the_client_identity_snapshot() {
    let original_key = "original-key";
    let replacement_key = "replacement-key";
    let provider = Arc::new(InMemoryClientIdentityProvider::new(
        ClientIdentitySnapshot::new([(
            ClientApiKeyHash::from_api_key(original_key),
            client(ClientStatus::Active),
        )]),
    ));
    let original_snapshot = provider.current_identities();
    let service = ApiKeyAuthenticationService::new(provider.clone());

    provider.replace(ClientIdentitySnapshot::new([(
        ClientApiKeyHash::from_api_key(replacement_key),
        client(ClientStatus::Active),
    )]));

    let replacement_snapshot = provider.current_identities();
    assert!(!Arc::ptr_eq(&original_snapshot, &replacement_snapshot));
    assert!(
        service
            .authenticate(&bearer_headers(original_key))
            .await
            .is_err()
    );
    assert!(
        service
            .authenticate(&bearer_headers(replacement_key))
            .await
            .is_ok()
    );
}

#[tokio::test]
async fn rejects_missing_malformed_and_unknown_credentials() {
    let service = authentication_service(VALID_API_KEY, client(ClientStatus::Active));
    let malformed = [
        "Basic abc",
        "Bearer",
        "Bearer first second",
        "NotBearer abc",
    ];

    assert!(service.authenticate(&HeaderMap::new()).await.is_err());
    assert!(
        service
            .authenticate(&bearer_headers("unknown-key"))
            .await
            .is_err()
    );

    for value in malformed {
        let mut headers = HeaderMap::new();
        headers.insert(AUTHORIZATION, HeaderValue::from_str(value).unwrap());
        assert!(service.authenticate(&headers).await.is_err());
    }
}

#[tokio::test]
async fn rejects_disabled_expired_and_revoked_clients() {
    let disabled = authentication_service(VALID_API_KEY, client(ClientStatus::Disabled));
    assert!(
        disabled
            .authenticate(&bearer_headers(VALID_API_KEY))
            .await
            .is_err()
    );

    let mut expired_client = client(ClientStatus::Active);
    expired_client.expires_at = Some(SystemTime::now() - Duration::from_secs(1));
    let expired = authentication_service(VALID_API_KEY, expired_client);
    assert!(
        expired
            .authenticate(&bearer_headers(VALID_API_KEY))
            .await
            .is_err()
    );

    let mut revoked_client = client(ClientStatus::Active);
    revoked_client.revoked_at = Some(SystemTime::now() - Duration::from_secs(1));
    let revoked = authentication_service(VALID_API_KEY, revoked_client);
    assert!(
        revoked
            .authenticate(&bearer_headers(VALID_API_KEY))
            .await
            .is_err()
    );
}

#[tokio::test]
async fn protects_every_registered_v1_route() {
    let application = app(Arc::new(authentication_service(
        VALID_API_KEY,
        client(ClientStatus::Active),
    )));
    let routes = [
        ("POST", "/v1/chat/completions"),
        ("POST", "/v1/responses"),
        ("POST", "/v1/decisions"),
        ("POST", "/v1/embeddings"),
        ("GET", "/v1/models"),
    ];

    for (method, uri) in routes {
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .body(Body::empty())
            .unwrap();
        let response = application.clone().oneshot(request).await.unwrap();

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "{uri}");
        assert_eq!(response.headers()["www-authenticate"], "Bearer");
    }
}

#[tokio::test]
async fn decision_route_is_registered_but_not_implemented() {
    let application = app(Arc::new(authentication_service(
        VALID_API_KEY,
        client(ClientStatus::Active),
    )));
    let request = Request::post("/v1/decisions")
        .header(AUTHORIZATION, format!("Bearer {VALID_API_KEY}"))
        .body(Body::empty())
        .unwrap();

    let response = application.oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::NOT_IMPLEMENTED);
}

#[tokio::test]
async fn legacy_completion_route_is_not_registered() {
    let application = app(Arc::new(authentication_service(
        VALID_API_KEY,
        client(ClientStatus::Active),
    )));
    let request = Request::post("/v1/completions")
        .body(Body::empty())
        .unwrap();

    let response = application.oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn decision_route_is_registered_but_not_implemented() {
    let application = app(Arc::new(authentication_service(
        VALID_API_KEY,
        client(ClientStatus::Active),
    )));
    let request = Request::post("/v1/decisions")
        .header(AUTHORIZATION, format!("Bearer {VALID_API_KEY}"))
        .body(Body::empty())
        .unwrap();

    let response = application.oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::NOT_IMPLEMENTED);
}

#[tokio::test]
async fn returns_a_generic_openai_shaped_authentication_error() {
    let application = app(Arc::new(authentication_service(
        VALID_API_KEY,
        client(ClientStatus::Active),
    )));
    let request = Request::get("/v1/models").body(Body::empty()).unwrap();
    let response = application.oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["error"]["type"], "authentication_error");
    assert_eq!(body["error"]["code"], "invalid_api_key");
    assert!(!body.to_string().contains(VALID_API_KEY));
}

#[tokio::test]
async fn operational_routes_remain_public() {
    let application = app(Arc::new(authentication_service(
        VALID_API_KEY,
        client(ClientStatus::Active),
    )));

    for uri in ["/health", "/ready"] {
        let response = application
            .clone()
            .oneshot(Request::get(uri).body(Body::empty()).unwrap())
            .await
            .unwrap();
        // These routes answer without credentials. `/ready` reports 503 here because this
        // fixture installs no configuration providers, which is a readiness answer rather
        // than an authentication one.
        assert_ne!(response.status(), StatusCode::UNAUTHORIZED, "{uri}");
    }

    let health = application
        .oneshot(Request::get("/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(health.status(), StatusCode::OK);
}
