use llm_mesh_gateway::api::v1::models::ChatCompletionRequest;
use serde_json::json;

#[test]
fn gateway_timeout_is_not_serialized_upstream() {
    let request: ChatCompletionRequest = serde_json::from_value(json!({
        "model": "gpt-4o-mini",
        "messages": [{"role": "user", "content": "hello"}],
        "timeout": 2.5
    }))
    .unwrap();
    let body = serde_json::to_value(request).unwrap();

    assert!(body.get("timeout").is_none());
}
