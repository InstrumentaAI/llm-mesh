use llm_mesh_gateway::api::v1::models::ChatCompletionRequest;
use llm_mesh_gateway::providers::ProviderName;
use llm_mesh_gateway::services::{
    InMemoryModelCatalogProvider, InMemoryModelRoutingProvider, ModelCatalogSnapshot,
    ModelRoutingPolicyService, ModelRoutingSnapshot, PolicyError, PolicyService, RouteTarget,
};
use serde_json::json;
use std::sync::Arc;

fn request(model: &str, model_fallbacks: Vec<&str>) -> ChatCompletionRequest {
    serde_json::from_value(json!({
        "model": model,
        "messages": [{"role": "user", "content": "hello"}],
        "model_fallbacks": model_fallbacks,
    }))
    .unwrap()
}

fn target(provider_model: &str) -> RouteTarget {
    RouteTarget {
        provider: ProviderName::OpenAi,
        provider_model: provider_model.to_owned(),
    }
}

fn policy_service(
    aliases: impl IntoIterator<Item = (String, RouteTarget)>,
    known_models: impl IntoIterator<Item = (String, RouteTarget)>,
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

    let routed = policy.route(request("openai-small", vec![])).await.unwrap();

    assert_eq!(routed.provider, ProviderName::OpenAi);
    assert_eq!(routed.request.model, "gpt-4o-mini");
}

#[tokio::test]
async fn resolves_a_known_raw_model_from_the_catalog() {
    let policy = policy_service([], [("gpt-4o".to_owned(), target("gpt-4o"))]);

    let routed = policy.route(request("gpt-4o", vec![])).await.unwrap();

    assert_eq!(routed.provider, ProviderName::OpenAi);
    assert_eq!(routed.request.model, "gpt-4o");
}

#[tokio::test]
async fn rejects_an_unknown_model() {
    let policy = policy_service([], []);

    let error = policy
        .route(request("made-up-model", vec![]))
        .await
        .unwrap_err();

    assert!(matches!(error, PolicyError::Rejected(message) if message.contains("made-up-model")));
}

#[tokio::test]
async fn rejects_an_unknown_model_in_fallbacks() {
    let policy = policy_service([], [("gpt-4o".to_owned(), target("gpt-4o"))]);

    let error = policy
        .route(request("gpt-4o", vec!["made-up-model"]))
        .await
        .unwrap_err();

    assert!(matches!(error, PolicyError::Rejected(message) if message.contains("made-up-model")));
}

#[tokio::test]
async fn resolves_model_fallbacks_in_order_without_executing_them() {
    let policy = policy_service(
        [("openai-small".to_owned(), target("gpt-4o-mini"))],
        [
            ("gpt-4o".to_owned(), target("gpt-4o")),
            ("claude-3-5-haiku".to_owned(), target("claude-3-5-haiku")),
        ],
    );

    let routed = policy
        .route(request("openai-small", vec!["gpt-4o", "claude-3-5-haiku"]))
        .await
        .unwrap();

    assert_eq!(
        routed.model_fallbacks,
        vec![target("gpt-4o"), target("claude-3-5-haiku")]
    );
}
