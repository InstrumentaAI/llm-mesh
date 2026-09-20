use llm_mesh_gateway::api::v1::models::ChatCompletionRequest;
use llm_mesh_gateway::providers::ProviderName;
use llm_mesh_gateway::services::{
    ApiKeyAuthenticationService, AuthenticationService, ClientApiKeyHash,
    ClientAuthenticationRecord, ClientIdentitySnapshot, ClientIdentityView, ClientStatus,
    GatewaySnapshot, GatewaySnapshotProvider, InMemoryGatewaySnapshotProvider,
    ModelCatalogSnapshot, ModelCatalogView, ModelRoutingPolicyService, ModelRoutingSnapshot,
    ModelRoutingView, PolicyService, RouteTarget,
};
use serde_json::json;
use std::sync::Arc;
use uuid::Uuid;

fn request(model: &str) -> ChatCompletionRequest {
    serde_json::from_value(json!({
        "model": model,
        "messages": [{"role": "user", "content": "hello"}],
    }))
    .unwrap()
}

fn target(provider_model: &str) -> RouteTarget {
    RouteTarget {
        provider: ProviderName::OpenAi,
        provider_model: provider_model.to_owned(),
    }
}

/// Confirms authentication and routing consume the same shared snapshot,
/// rather than two independently maintained copies.
#[tokio::test]
async fn authentication_and_routing_read_the_same_snapshot() {
    let clients = ClientIdentitySnapshot::new([(
        ClientApiKeyHash::from_api_key("caller-key"),
        ClientAuthenticationRecord {
            id: Uuid::from_u128(1),
            name: "caller".to_owned(),
            client_type: "service".to_owned(),
            status: ClientStatus::Active,
            expires_at: None,
            revoked_at: None,
        },
    )]);
    let routing = ModelRoutingSnapshot::new([("openai-small".to_owned(), target("gpt-4o-mini"))]);

    let snapshot_provider: Arc<dyn GatewaySnapshotProvider> =
        Arc::new(InMemoryGatewaySnapshotProvider::new(GatewaySnapshot::new(
            clients,
            routing,
            ModelCatalogSnapshot::default(),
        )));

    let authentication_service = ApiKeyAuthenticationService::new(Arc::new(
        ClientIdentityView::new(snapshot_provider.clone()),
    ));
    let policy_service = ModelRoutingPolicyService::new(
        Arc::new(ModelRoutingView::new(snapshot_provider.clone())),
        Arc::new(ModelCatalogView::new(snapshot_provider)),
    );

    let mut headers = axum::http::HeaderMap::new();
    headers.insert(
        axum::http::header::AUTHORIZATION,
        "Bearer caller-key".parse().unwrap(),
    );
    let authenticated = authentication_service.authenticate(&headers).await.unwrap();
    assert_eq!(authenticated.name, "caller");

    let routed = policy_service.route(request("openai-small")).await.unwrap();
    assert_eq!(routed.provider, ProviderName::OpenAi);
    assert_eq!(routed.request.model, "gpt-4o-mini");
}

/// Confirms replacing the snapshot updates the routing domain, and that a
/// raw model name is only ever routed while it is a known catalog entry.
#[tokio::test]
async fn replacing_the_snapshot_updates_routing() {
    let initial = GatewaySnapshot::new(
        ClientIdentitySnapshot::default(),
        ModelRoutingSnapshot::default(),
        ModelCatalogSnapshot::new([("openai-small".to_owned(), target("openai-small"))]),
    );
    let snapshot_provider = Arc::new(InMemoryGatewaySnapshotProvider::new(initial));
    let policy_service = ModelRoutingPolicyService::new(
        Arc::new(ModelRoutingView::new(
            snapshot_provider.clone() as Arc<dyn GatewaySnapshotProvider>
        )),
        Arc::new(ModelCatalogView::new(
            snapshot_provider.clone() as Arc<dyn GatewaySnapshotProvider>
        )),
    );

    let routed_before = policy_service.route(request("openai-small")).await.unwrap();
    assert_eq!(routed_before.request.model, "openai-small");

    let routing = ModelRoutingSnapshot::new([("openai-small".to_owned(), target("gpt-4o-mini"))]);
    snapshot_provider.replace(GatewaySnapshot::new(
        ClientIdentitySnapshot::default(),
        routing,
        ModelCatalogSnapshot::default(),
    ));

    let routed_after = policy_service.route(request("openai-small")).await.unwrap();
    assert_eq!(routed_after.request.model, "gpt-4o-mini");
}
