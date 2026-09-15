use llm_mesh_gateway::api::v1::models::ChatCompletionRequest;
use serde_json::json;

#[test]
fn deserializes_supported_and_additional_parameters() {
    let request: ChatCompletionRequest = serde_json::from_value(json!({
        "model": "gpt-4o-mini",
        "messages": [{"role": "user", "content": "hello"}],
        "timeout": 15.5,
        "temperature": 0.7,
        "top_p": 0.9,
        "n": 1,
        "stream": false,
        "stream_options": {"include_usage": true},
        "stop": ["DONE"],
        "max_completion_tokens": 50,
        "presence_penalty": 0.1,
        "frequency_penalty": -0.1,
        "logit_bias": {"123": -10},
        "user": "caller-1",
        "response_format": {"type": "json_object"},
        "seed": 42,
        "tools": [{"type": "function", "function": {"name": "lookup"}}],
        "tool_choice": "auto",
        "parallel_tool_calls": true,
        "logprobs": true,
        "top_logprobs": 3,
        "safety_identifier": "safe-user-id",
        "functions": [{"name": "legacy_lookup"}],
        "function_call": "auto",
        "custom_parameter": "preserved"
    }))
    .unwrap();

    assert_eq!(request.model, "gpt-4o-mini");
    assert_eq!(request.messages.len(), 1);
    assert_eq!(request.top_logprobs, Some(3));
    assert_eq!(request.safety_identifier.as_deref(), Some("safe-user-id"));
    assert_eq!(request.extra["custom_parameter"], json!("preserved"));
    assert!(request.validate().is_ok());
}

#[test]
fn rejects_gateway_managed_parameters() {
    let request: ChatCompletionRequest = serde_json::from_value(json!({
        "model": "gpt-4o-mini",
        "messages": [{"role": "user", "content": "hello"}],
        "api_key": "caller-controlled-secret"
    }))
    .unwrap();

    assert!(request.validate().unwrap_err().contains("gateway-managed"));
}
