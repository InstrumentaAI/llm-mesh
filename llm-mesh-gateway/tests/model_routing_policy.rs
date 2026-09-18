use llm_mesh_gateway::api::v1::models::ChatCompletionRequest;
use llm_mesh_gateway::providers::ProviderName;
use llm_mesh_gateway::services::{
    InMemoryModelRoutingProvider, ModelRoutingPolicyService, ModelRoutingSnapshot, PolicyService,
    RouteTarget,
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

fn policy_service_with_alias(alias: &str, target: RouteTarget) -> ModelRoutingPolicyService {
    let snapshot = ModelRoutingSnapshot::new([(alias.to_owned(), target)]);
    ModelRoutingPolicyService::new(Arc::new(InMemoryModelRoutingProvider::new(snapshot)))
}

#[tokio::test]
async fn resolves_a_configured_alias_to_its_target() {
    let policy = policy_service_with_alias(
        "openai-small",
        RouteTarget {
            provider: ProviderName::OpenAi,
            provider_model: "gpt-4o-mini".to_owned(),
        },
    );

    let routed = policy
        .route(request("openai-small", vec![]))
        .await
        .unwrap();

    assert_eq!(routed.provider, ProviderName::OpenAi);
    assert_eq!(routed.request.model, "gpt-4o-mini");
}

#[tokio::test]
async fn treats_a_non_aliased_name_as_raw_passthrough() {
    let policy = policy_service_with_alias(
        "openai-small",
        RouteTarget {
            provider: ProviderName::OpenAi,
            provider_model: "gpt-4o-mini".to_owned(),
        },
    );

    let routed = policy.route(request("gpt-4o", vec![])).await.unwrap();

    assert_eq!(routed.provider, ProviderName::OpenAi);
    assert_eq!(routed.request.model, "gpt-4o");
}

#[tokio::test]
async fn resolves_model_fallbacks_in_order_without_executing_them() {
    let policy = policy_service_with_alias(
        "openai-small",
        RouteTarget {
            provider: ProviderName::OpenAi,
            provider_model: "gpt-4o-mini".to_owned(),
        },
    );

    let routed = policy
        .route(request("openai-small", vec!["gpt-4o", "claude-3-5-haiku"]))
        .await
        .unwrap();

    assert_eq!(
        routed.model_fallbacks,
        vec![
            RouteTarget {
                provider: ProviderName::OpenAi,
                provider_model: "gpt-4o".to_owned(),
            },
            RouteTarget {
                provider: ProviderName::OpenAi,
                provider_model: "claude-3-5-haiku".to_owned(),
            },
        ]
    );
}
