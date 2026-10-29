use serde_json::json;

use super::*;

#[test]
fn accepts_every_supported_input_shape() {
    for input in [
        json!("hello"),
        json!(["hello", "world"]),
        json!([15339, 1917]),
        json!([[15339, 1917], [14957]]),
    ] {
        let request: EmbeddingRequest = serde_json::from_value(json!({
            "model": "text-embedding-3-small",
            "input": input
        }))
        .unwrap();

        assert_eq!(request.validate(), Ok(()));
    }
}

#[test]
fn rejects_empty_inputs() {
    for input in [json!(""), json!([]), json!([""]), json!([[]])] {
        let request: EmbeddingRequest = serde_json::from_value(json!({
            "model": "text-embedding-3-small",
            "input": input
        }))
        .unwrap();

        assert_eq!(
            request.validate(),
            Err("input must not be empty".to_owned())
        );
    }
}

#[test]
fn rejects_zero_dimensions() {
    let request: EmbeddingRequest = serde_json::from_value(json!({
        "model": "text-embedding-3-small",
        "input": "hello",
        "dimensions": 0
    }))
    .unwrap();

    assert_eq!(
        request.validate(),
        Err("dimensions must be greater than zero".to_owned())
    );
}

#[test]
fn omits_gateway_only_fields_when_serializing() {
    let request: EmbeddingRequest = serde_json::from_value(json!({
        "model": "text-embedding-3-small",
        "input": "hello",
        "encoding_format": "base64",
        "timeout": 3,
        "model_fallbacks": ["embedding-fallback"]
    }))
    .unwrap();

    let serialized = serde_json::to_value(request).unwrap();

    assert_eq!(serialized["encoding_format"], "base64");
    assert!(serialized.get("timeout").is_none());
    assert!(serialized.get("model_fallbacks").is_none());
}

#[test]
fn decodes_float_and_base64_embeddings() {
    let float_response: EmbeddingResponse = serde_json::from_value(json!({
        "object": "list",
        "data": [{
            "object": "embedding",
            "embedding": [0.1, -0.2],
            "index": 0
        }],
        "model": "text-embedding-3-small",
        "usage": {"prompt_tokens": 2, "total_tokens": 2}
    }))
    .unwrap();
    let base64_response: EmbeddingResponse = serde_json::from_value(json!({
        "object": "list",
        "data": [{
            "object": "embedding",
            "embedding": "ZmFrZS1lbWJlZGRpbmc=",
            "index": 0
        }],
        "model": "text-embedding-3-small",
        "usage": {"prompt_tokens": 2, "total_tokens": 2}
    }))
    .unwrap();

    assert!(matches!(
        float_response.data[0].embedding,
        EmbeddingVector::Float(_)
    ));
    assert!(matches!(
        base64_response.data[0].embedding,
        EmbeddingVector::Base64(_)
    ));
    assert_eq!(float_response.total_tokens(), 2);
}
