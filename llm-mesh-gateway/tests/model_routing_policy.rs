use llm_mesh_gateway::providers::ProviderId;
use llm_mesh_gateway::services::{
    InMemoryModelCatalogProvider, InMemoryModelPermissionProvider, InMemoryModelRoutingProvider,
    ModelCatalogSnapshot, ModelPermissionSnapshot, ModelRoutingPolicyService, ModelRoutingSnapshot,
    PolicyError, PolicyService, RouteTarget,
};
use std::sync::Arc;
use uuid::Uuid;

fn fallbacks(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

fn target(model_id: u128, provider_model: &str) -> RouteTarget {
    RouteTarget {
        model_id: Uuid::from_u128(model_id),
        provider_id: Uuid::from_u128(1),
        provider: ProviderId::OpenAi,
        provider_model: provider_model.to_owned(),
    }
}

fn policy_service(
    aliases: impl IntoIterator<Item = (String, Uuid)>,
    known_models: impl IntoIterator<Item = (String, RouteTarget)>,
) -> ModelRoutingPolicyService {
    ModelRoutingPolicyService::with_permissions(
        Arc::new(InMemoryModelRoutingProvider::new(
            ModelRoutingSnapshot::new(aliases),
        )),
        Arc::new(InMemoryModelCatalogProvider::new(
            ModelCatalogSnapshot::new(
                known_models
                    .into_iter()
                    .map(|(name, target)| (name, target, 1_789_156_800)),
            ),
        )),
        Arc::new(InMemoryModelPermissionProvider::new(
            ModelPermissionSnapshot::default(),
        )),
    )
}

#[test]
fn rejects_model_access_without_an_explicit_permission() {
    let policy = policy_service([], []);

    let error = policy
        .authorize_model(Uuid::from_u128(1), Uuid::from_u128(2))
        .unwrap_err();

    assert!(matches!(error, PolicyError::ModelAccessDenied));
}

#[tokio::test]
async fn resolves_a_configured_alias_to_its_target() {
    let policy = policy_service(
        [("openai-small".to_owned(), Uuid::from_u128(1))],
        [(
            "local-openai/gpt-4o-mini".to_owned(),
            target(1, "gpt-4o-mini"),
        )],
    );

    let routed = policy.route_model("openai-small", &[]).await.unwrap();

    assert_eq!(routed.provider, ProviderId::OpenAi);
    assert_eq!(routed.provider_model, "gpt-4o-mini");
}

#[tokio::test]
async fn resolves_a_known_catalog_name() {
    let policy = policy_service(
        [],
        [("local-openai/gpt-4o".to_owned(), target(1, "gpt-4o"))],
    );

    let routed = policy
        .route_model("local-openai/gpt-4o", &[])
        .await
        .unwrap();

    assert_eq!(routed.provider, ProviderId::OpenAi);
    assert_eq!(routed.provider_model, "gpt-4o");
}

#[tokio::test]
async fn resolves_a_unique_raw_provider_model_name() {
    let policy = policy_service(
        [],
        [("local-openai/gpt-4o".to_owned(), target(1, "gpt-4o"))],
    );

    let routed = policy.route_model("gpt-4o", &[]).await.unwrap();

    assert_eq!(routed.provider_model, "gpt-4o");
}

#[tokio::test]
async fn rejects_an_ambiguous_raw_provider_model_name() {
    let policy = policy_service(
        [],
        [
            ("local-openai/gpt-4o".to_owned(), target(1, "gpt-4o")),
            ("azure-openai/gpt-4o".to_owned(), target(2, "gpt-4o")),
        ],
    );

    let error = policy.route_model("gpt-4o", &[]).await.unwrap_err();

    assert!(matches!(error, PolicyError::Rejected(message) if message.contains("ambiguous")));
}

#[tokio::test]
async fn resolves_qualified_names_when_raw_provider_model_is_ambiguous() {
    let policy = policy_service(
        [],
        [
            ("local-openai/gpt-4o".to_owned(), target(1, "gpt-4o")),
            ("azure-openai/gpt-4o".to_owned(), target(2, "gpt-4o")),
        ],
    );

    let routed = policy
        .route_model("azure-openai/gpt-4o", &[])
        .await
        .unwrap();

    assert_eq!(routed.model_id, Uuid::from_u128(2));
}

#[tokio::test]
async fn rejects_an_alias_whose_model_is_not_in_the_catalog() {
    let policy = policy_service([("stale-alias".to_owned(), Uuid::from_u128(99))], []);

    let error = policy.route_model("stale-alias", &[]).await.unwrap_err();

    assert!(matches!(error, PolicyError::Rejected(message) if message.contains("unavailable")));
}

#[tokio::test]
async fn rejects_an_unknown_model() {
    let policy = policy_service([], []);

    let error = policy.route_model("made-up-model", &[]).await.unwrap_err();

    assert!(matches!(error, PolicyError::Rejected(message) if message.contains("made-up-model")));
}

#[tokio::test]
async fn rejects_an_unknown_model_in_fallbacks() {
    let policy = policy_service(
        [],
        [("local-openai/gpt-4o".to_owned(), target(1, "gpt-4o"))],
    );

    let error = policy
        .route_model("local-openai/gpt-4o", &fallbacks(&["made-up-model"]))
        .await
        .unwrap_err();

    assert!(matches!(error, PolicyError::Rejected(message) if message.contains("made-up-model")));
}

#[tokio::test]
async fn resolves_model_fallbacks_in_order_without_executing_them() {
    let policy = policy_service(
        [("openai-small".to_owned(), Uuid::from_u128(1))],
        [
            (
                "local-openai/gpt-4o-mini".to_owned(),
                target(1, "gpt-4o-mini"),
            ),
            ("local-openai/gpt-4o".to_owned(), target(2, "gpt-4o")),
            (
                "anthropic/claude-3-5-haiku".to_owned(),
                target(3, "claude-3-5-haiku"),
            ),
        ],
    );

    let routed = policy
        .route_model(
            "openai-small",
            &fallbacks(&["local-openai/gpt-4o", "anthropic/claude-3-5-haiku"]),
        )
        .await
        .unwrap();

    assert_eq!(
        routed.model_fallbacks,
        vec![target(2, "gpt-4o"), target(3, "claude-3-5-haiku")]
    );
}
