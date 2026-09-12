use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use llm_mesh_gateway::{
    app_state::AppState,
    providers::default_provider,
    routes::router,
    services::{UsageService, default_authentication_service, default_policy_service},
};
use tower::ServiceExt;

struct TestUsageService;

impl UsageService for TestUsageService {}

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
