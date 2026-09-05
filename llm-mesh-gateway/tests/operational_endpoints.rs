use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use tower::ServiceExt;

#[path = "../src/api/mod.rs"]
mod api;
#[path = "../src/app_state.rs"]
mod app_state;
#[path = "../src/health.rs"]
mod health;
#[path = "../src/readiness.rs"]
mod readiness;
#[path = "../src/routes.rs"]
mod routes;
#[path = "../src/services/mod.rs"]
mod services;
#[path = "../src/stores/mod.rs"]
mod stores;

use app_state::AppState;
use routes::router;
use services::{UsageService, default_authentication_service, default_policy_service};

struct TestUsageService;

impl UsageService for TestUsageService {}

fn test_app_state() -> AppState {
    AppState::new(
        default_authentication_service(),
        default_policy_service(),
        std::sync::Arc::new(TestUsageService),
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
