use std::sync::Arc;

use async_trait::async_trait;
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use llm_mesh_gateway::{
    app_state::{AppState, ConfigurationSnapshotProviders},
    providers::ProviderRegistry,
    routes::router,
    services::{
        QuotaContext, UsageError, UsageService, default_authentication_service,
        default_policy_service,
    },
};
use tower::ServiceExt;
use uuid::Uuid;

struct TestUsageService;

#[async_trait]
impl UsageService for TestUsageService {
    async fn validate_quota(&self, _client_id: Uuid) -> Result<Option<QuotaContext>, UsageError> {
        Ok(None)
    }

    async fn update_quota(&self, _context: &QuotaContext, _tokens: u64) -> Result<(), UsageError> {
        Ok(())
    }

    async fn check_readiness(&self) -> Result<(), UsageError> {
        Ok(())
    }
}

struct UnavailableUsageService;

#[async_trait]
impl UsageService for UnavailableUsageService {
    async fn validate_quota(&self, _client_id: Uuid) -> Result<Option<QuotaContext>, UsageError> {
        Ok(None)
    }

    async fn update_quota(&self, _context: &QuotaContext, _tokens: u64) -> Result<(), UsageError> {
        Ok(())
    }

    async fn check_readiness(&self) -> Result<(), UsageError> {
        Err(UsageError::Unavailable(
            "usage store unreachable".to_owned(),
        ))
    }
}

fn test_app_state() -> AppState {
    AppState::new(
        default_authentication_service(),
        default_policy_service(),
        Arc::new(TestUsageService),
        Arc::new(ProviderRegistry::default()),
    )
}

/// Builds providers whose domains have each published once, so configuration reads as ready.
fn loaded_configuration() -> ConfigurationSnapshotProviders {
    let configuration = ConfigurationSnapshotProviders::default();
    configuration
        .client_identities()
        .replace(Default::default());
    configuration.model_routing().replace(Default::default());
    configuration.model_catalog().replace(Default::default());
    configuration
        .rate_limit_policies()
        .replace(Default::default());
    configuration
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

/// Verifies that readiness reports OK once configuration loaded and the usage store answers.
#[tokio::test]
async fn readiness_returns_ok_when_usage_store_is_reachable() {
    let state = test_app_state().with_configuration_snapshot_providers(loaded_configuration());

    let response = router(state)
        .oneshot(Request::get("/ready").body(Body::empty()).unwrap())
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}

/// Verifies that the gateway remains unavailable while initial configuration is loading.
#[tokio::test]
async fn readiness_returns_service_unavailable_before_configuration_loads() {
    let state = test_app_state()
        .with_configuration_snapshot_providers(ConfigurationSnapshotProviders::default());

    let response = router(state)
        .oneshot(Request::get("/ready").body(Body::empty()).unwrap())
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
}

#[test]
fn configuration_readiness_tracks_initial_provider_publications() {
    let configuration = ConfigurationSnapshotProviders::default();

    assert!(!configuration.is_ready());

    configuration
        .client_identities()
        .replace(Default::default());
    assert!(!configuration.is_ready());

    configuration.model_routing().replace(Default::default());
    assert!(!configuration.is_ready());

    configuration.model_catalog().replace(Default::default());
    assert!(!configuration.is_ready());

    configuration
        .rate_limit_policies()
        .replace(Default::default());
    assert!(configuration.is_ready());

    configuration
        .client_identities()
        .replace(Default::default());
    assert!(configuration.is_ready());
}

/// Verifies that readiness reports unavailable when the usage store is not reachable.
#[tokio::test]
async fn readiness_returns_service_unavailable_when_usage_store_is_unreachable() {
    let state = AppState::new(
        default_authentication_service(),
        default_policy_service(),
        Arc::new(UnavailableUsageService),
        Arc::new(ProviderRegistry::default()),
    )
    .with_configuration_snapshot_providers(loaded_configuration());

    let response = router(state)
        .oneshot(Request::get("/ready").body(Body::empty()).unwrap())
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
}
