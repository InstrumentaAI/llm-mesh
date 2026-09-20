use async_trait::async_trait;
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use llm_mesh_gateway::{
    api::v1::models::{ChatCompletionRequest, ChatCompletionResponse},
    app_state::AppState,
    configuration::ConfigurationReadiness,
    providers::default_provider,
    routes::router,
    services::{UsageError, UsageService, default_authentication_service, default_policy_service},
};
use tower::ServiceExt;

struct TestUsageService;

#[async_trait]
impl UsageService for TestUsageService {
    async fn track_chat_completion(
        &self,
        _request: &ChatCompletionRequest,
        _response: &ChatCompletionResponse,
    ) -> Result<(), UsageError> {
        Ok(())
    }
}

fn test_app_state() -> AppState {
    AppState::new(
        default_authentication_service(),
        default_policy_service(),
        std::sync::Arc::new(TestUsageService),
        default_provider(),
    )
}

/// Verifies that a running gateway reports process liveness.
#[tokio::test]
async fn health_returns_ok() {
    let response = router(test_app_state())
        .oneshot(Request::get("/health").body(Body::empty()).unwrap())
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}

/// Verifies that the dependency-free skeleton accepts inference traffic.
#[tokio::test]
async fn readiness_returns_ok_without_dependencies() {
    let response = router(test_app_state())
        .oneshot(Request::get("/ready").body(Body::empty()).unwrap())
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}

/// Verifies that the gateway remains unavailable while initial configuration is loading.
#[tokio::test]
async fn readiness_returns_service_unavailable_before_configuration_loads() {
    let state = test_app_state().with_configuration_readiness(ConfigurationReadiness::new());
    let response = router(state)
        .oneshot(Request::get("/ready").body(Body::empty()).unwrap())
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
}
