use serde_json::json;

use super::*;

/// Verifies that the smallest supported text request is accepted.
#[test]
fn validates_a_minimal_text_request() {
    let request: ResponseRequest = serde_json::from_value(json!({
        "model": "gpt-4o-mini",
        "input": "hello"
    }))
    .unwrap();

    assert!(request.validate().is_ok());
}

/// Verifies that both supported input representations reject empty input.
#[test]
fn rejects_empty_input() {
    for input in [json!(""), json!([])] {
        let request: ResponseRequest = serde_json::from_value(json!({
            "model": "gpt-4o-mini",
            "input": input
        }))
        .unwrap();

        assert!(request.validate().is_err());
    }
}

/// Verifies that unknown API fields survive a deserialize-and-serialize cycle.
#[test]
fn preserves_unmodeled_api_fields() {
    let request: ResponseRequest = serde_json::from_value(json!({
        "model": "gpt-4o-mini",
        "input": "hello",
        "service_tier": "default"
    }))
    .unwrap();

    let serialized = serde_json::to_value(request).unwrap();

    assert_eq!(serialized["service_tier"], "default");
}

/// Verifies that gateway-only routing and timeout fields are not sent upstream.
#[test]
fn omits_gateway_only_fields_when_serializing() {
    let request: ResponseRequest = serde_json::from_value(json!({
        "model": "gpt-4o-mini",
        "input": "hello",
        "timeout": 30,
        "model_fallbacks": ["gpt-4o"]
    }))
    .unwrap();

    let serialized = serde_json::to_value(request).unwrap();

    assert!(serialized.get("timeout").is_none());
    assert!(serialized.get("model_fallbacks").is_none());
}

/// Verifies that usage can be read by the quota service without understanding output items.
#[test]
fn reads_total_token_usage() {
    let response: ModelResponse = serde_json::from_value(json!({
        "id": "resp_test",
        "object": "response",
        "created_at": 1_789_156_800_u64,
        "status": "completed",
        "model": "gpt-4o-mini",
        "output": [],
        "usage": {
            "input_tokens": 5,
            "output_tokens": 2,
            "total_tokens": 7
        }
    }))
    .unwrap();

    assert_eq!(response.total_tokens(), Some(7));
}
