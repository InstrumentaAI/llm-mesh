use std::sync::Arc;

use async_trait::async_trait;
use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use llm_mesh_gateway::{
    app_state::AppState,
    providers::ProviderId,
    routes::router,
    services::{
        ApiKeyAuthenticationService, ClientApiKeyHash, ClientAuthenticationRecord,
        ClientIdentitySnapshot, ClientStatus, InMemoryClientIdentityProvider,
        InMemoryModelCatalogProvider, InMemoryModelPermissionProvider,
        InMemoryModelRoutingProvider, InMemoryProviderService, ModelCatalogSnapshot,
        ModelPermissionSnapshot, ModelRoutingPolicyService, ModelRoutingSnapshot,
        RequestLimitContext, RequestLimitError, RouteTarget, UsageLimitService, no_rate_limits,
    },
};
use tower::ServiceExt;
use uuid::Uuid;

const TEST_API_KEY: &str = "llm_mesh_model_catalog_key";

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

fn test_app(models: ModelCatalogSnapshot) -> axum::Router {
    let identities = ClientIdentitySnapshot::new([(
        ClientApiKeyHash::from_api_key(TEST_API_KEY),
        ClientAuthenticationRecord {
            id: Uuid::from_u128(1),
            name: "test-client".to_owned(),
            client_type: "service".to_owned(),
            status: ClientStatus::Active,
            expires_at: None,
            revoked_at: None,
        },
    )]);
    let authentication_service =
        ApiKeyAuthenticationService::new(Arc::new(InMemoryClientIdentityProvider::new(identities)));
    let policy_service = ModelRoutingPolicyService::with_permissions(
        Arc::new(InMemoryModelRoutingProvider::new(
            ModelRoutingSnapshot::default(),
        )),
        Arc::new(InMemoryModelCatalogProvider::new(models)),
        Arc::new(InMemoryModelPermissionProvider::new(
            ModelPermissionSnapshot::default(),
        )),
    );
    let state = AppState::new(
        Arc::new(authentication_service),
        Arc::new(policy_service),
        Arc::new(TestUsageLimitService),
        no_rate_limits(),
        Arc::new(InMemoryProviderService::default()),
    );

    router(state)
}

fn model(catalog_name: &str, provider_model: &str, created_at: i64) -> (String, RouteTarget, i64) {
    (
        catalog_name.to_owned(),
        RouteTarget {
            model_id: Uuid::from_u128(created_at as u128),
            provider_id: Uuid::from_u128(1),
            provider: ProviderId::OpenAi,
            provider_model: provider_model.to_owned(),
        },
        created_at,
    )
}

#[tokio::test]
async fn lists_available_models_in_id_order() {
    let application = test_app(ModelCatalogSnapshot::new([
        model("local-openai/z-model", "z-model", 200),
        model("local-openai/a-model", "a-model", 100),
    ]));
    let request = Request::get("/v1/models")
        .header("authorization", format!("Bearer {TEST_API_KEY}"))
        .body(Body::empty())
        .unwrap();

    let response = application.oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["object"], "list");
    assert_eq!(body["data"][0]["id"], "local-openai/a-model");
    assert_eq!(body["data"][0]["created"], 100);
    assert_eq!(body["data"][0]["owned_by"], "openai");
    assert_eq!(body["data"][0]["object"], "model");
    assert!(body["data"][0]["shutdown_date"].is_null());
    assert_eq!(body["data"][1]["id"], "local-openai/z-model");
}

#[tokio::test]
async fn returns_an_empty_model_list() {
    let application = test_app(ModelCatalogSnapshot::default());
    let request = Request::get("/v1/models")
        .header("authorization", format!("Bearer {TEST_API_KEY}"))
        .body(Body::empty())
        .unwrap();

    let response = application.oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["object"], "list");
    assert_eq!(body["data"], serde_json::json!([]));
}
