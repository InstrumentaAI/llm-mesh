use std::sync::Arc;

use axum::http::{HeaderMap, header::AUTHORIZATION};
use llm_mesh_gateway::{
    providers::ProviderId,
    services::{
        ApiKeyAuthenticationService, AuthenticationService, ClientApiKeyHash,
        ClientAuthenticationRecord, ClientIdentitySnapshot, ClientStatus,
        InMemoryClientIdentityProvider, InMemoryModelCatalogProvider,
        InMemoryModelPermissionProvider, InMemoryModelRoutingProvider, ModelCatalogSnapshot,
        ModelPermissionSnapshot, ModelRoutingPolicyService, ModelRoutingSnapshot, PolicyService,
        RouteTarget,
    },
};
use uuid::Uuid;

fn target(model_id: u128, provider_model: &str) -> RouteTarget {
    RouteTarget {
        model_id: Uuid::from_u128(model_id),
        provider_id: Uuid::from_u128(1),
        provider: ProviderId::OpenAi,
        provider_model: provider_model.to_owned(),
    }
}

#[tokio::test]
async fn services_read_their_independent_snapshots() {
    let identities = Arc::new(InMemoryClientIdentityProvider::new(
        ClientIdentitySnapshot::new([(
            ClientApiKeyHash::from_api_key("caller-key"),
            ClientAuthenticationRecord {
                id: Uuid::from_u128(1),
                name: "caller".to_owned(),
                client_type: "service".to_owned(),
                status: ClientStatus::Active,
                expires_at: None,
                revoked_at: None,
            },
        )]),
    ));
    let routes = Arc::new(InMemoryModelRoutingProvider::new(
        ModelRoutingSnapshot::new([("openai-small".to_owned(), Uuid::from_u128(1))]),
    ));
    let models = Arc::new(InMemoryModelCatalogProvider::new(
        ModelCatalogSnapshot::new([(
            "gpt-4o-mini".to_owned(),
            target(1, "gpt-4o-mini"),
            1_789_156_800,
        )]),
    ));
    let authentication_service = ApiKeyAuthenticationService::new(identities);
    let policy_service = ModelRoutingPolicyService::with_permissions(
        routes,
        models,
        Arc::new(InMemoryModelPermissionProvider::new(
            ModelPermissionSnapshot::default(),
        )),
    );

    let mut headers = HeaderMap::new();
    headers.insert(AUTHORIZATION, "Bearer caller-key".parse().unwrap());

    let authenticated = authentication_service.authenticate(&headers).await.unwrap();
    let routed = policy_service
        .route_model("openai-small", &[])
        .await
        .unwrap();

    assert_eq!(authenticated.name, "caller");
    assert_eq!(routed.provider_model, "gpt-4o-mini");
}

#[tokio::test]
async fn replacing_routing_does_not_replace_the_model_catalog() {
    let routes = Arc::new(InMemoryModelRoutingProvider::new(
        ModelRoutingSnapshot::default(),
    ));
    let models = Arc::new(InMemoryModelCatalogProvider::new(
        ModelCatalogSnapshot::new([
            (
                "openai-small".to_owned(),
                target(1, "openai-small"),
                1_789_156_800,
            ),
            (
                "gpt-4o-mini".to_owned(),
                target(2, "gpt-4o-mini"),
                1_789_156_800,
            ),
        ]),
    ));
    let policy_service = ModelRoutingPolicyService::with_permissions(
        routes.clone(),
        models,
        Arc::new(InMemoryModelPermissionProvider::new(
            ModelPermissionSnapshot::default(),
        )),
    );

    let before = policy_service
        .route_model("openai-small", &[])
        .await
        .unwrap();
    routes.replace(ModelRoutingSnapshot::new([(
        "openai-small".to_owned(),
        Uuid::from_u128(2),
    )]));
    let after = policy_service
        .route_model("openai-small", &[])
        .await
        .unwrap();

    assert_eq!(before.provider_model, "openai-small");
    assert_eq!(after.provider_model, "gpt-4o-mini");
}
