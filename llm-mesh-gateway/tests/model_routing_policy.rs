use llm_mesh_gateway::providers::ProviderId;
use llm_mesh_gateway::services::{
    InMemoryModelCatalogProvider, InMemoryModelRoutingProvider, ModelCatalogSnapshot,
    ModelRoutingPolicyService, ModelRoutingSnapshot, ModelType, PolicyError, PolicyService,
    RouteTarget,
};
use std::sync::Arc;

fn fallbacks(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

fn target(provider_model: &str) -> RouteTarget {
    RouteTarget {
        provider: ProviderId::OpenAi,
        provider_model: provider_model.to_owned(),
    }
}

fn policy_service(
    aliases: impl IntoIterator<Item = (String, RouteTarget)>,
    known_models: impl IntoIterator<Item = (String, RouteTarget, ModelType)>,
) -> ModelRoutingPolicyService {
    ModelRoutingPolicyService::new(
        Arc::new(InMemoryModelRoutingProvider::new(
            ModelRoutingSnapshot::new(aliases),
        )),
        Arc::new(InMemoryModelCatalogProvider::new(
            ModelCatalogSnapshot::new(known_models),
        )),
    )
}

#[tokio::test]
async fn resolves_a_configured_alias_to_its_target() {
    let policy = policy_service([("openai-small".to_owned(), target("gpt-4o-mini"))], []);

    let routed = policy.route_model("openai-small", &[]).await.unwrap();

    assert_eq!(routed.provider, ProviderId::OpenAi);
    assert_eq!(routed.provider_model, "gpt-4o-mini");
}

#[tokio::test]
async fn resolves_a_known_raw_model_from_the_catalog() {
    let policy = policy_service(
        [],
        [("gpt-4o".to_owned(), target("gpt-4o"), ModelType::Chat)],
    );

    let routed = policy.route_model("gpt-4o", &[]).await.unwrap();

    assert_eq!(routed.provider, ProviderId::OpenAi);
    assert_eq!(routed.provider_model, "gpt-4o");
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
        [("gpt-4o".to_owned(), target("gpt-4o"), ModelType::Chat)],
    );

    let error = policy
        .route_model("gpt-4o", &fallbacks(&["made-up-model"]))
        .await
        .unwrap_err();

    assert!(matches!(error, PolicyError::Rejected(message) if message.contains("made-up-model")));
}

#[tokio::test]
async fn resolves_model_fallbacks_in_order_without_executing_them() {
    let policy = policy_service(
        [("openai-small".to_owned(), target("gpt-4o-mini"))],
        [
            ("gpt-4o".to_owned(), target("gpt-4o"), ModelType::Chat),
            (
                "claude-3-5-haiku".to_owned(),
                target("claude-3-5-haiku"),
                ModelType::Chat,
            ),
        ],
    );

    let routed = policy
        .route_model("openai-small", &fallbacks(&["gpt-4o", "claude-3-5-haiku"]))
        .await
        .unwrap();

    assert_eq!(
        routed.model_fallbacks,
        vec![target("gpt-4o"), target("claude-3-5-haiku")]
    );
}
