use std::{
    convert::Infallible,
    sync::{Arc, Mutex},
};

use axum::{
    Json, Router,
    body::{Body, Bytes},
    extract::State,
    http::{Response, header::CONTENT_TYPE},
    routing::post,
};
use futures_util::{StreamExt, stream};
use serde_json::json;
use tokio::net::TcpListener;

use super::*;

/// Verifies that each upstream status maps to the category the gateway acts on.
#[test]
fn maps_upstream_status_to_an_error_category() {
    let cases = [
        (StatusCode::UNAUTHORIZED, ProviderErrorKind::Authentication),
        (StatusCode::FORBIDDEN, ProviderErrorKind::Authentication),
        (StatusCode::TOO_MANY_REQUESTS, ProviderErrorKind::RateLimit),
        (StatusCode::BAD_REQUEST, ProviderErrorKind::InvalidRequest),
        (StatusCode::NOT_FOUND, ProviderErrorKind::InvalidRequest),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            ProviderErrorKind::InvalidRequest,
        ),
        (
            StatusCode::SERVICE_UNAVAILABLE,
            ProviderErrorKind::Overloaded,
        ),
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            ProviderErrorKind::ProviderUnavailable,
        ),
        (
            StatusCode::BAD_GATEWAY,
            ProviderErrorKind::ProviderUnavailable,
        ),
        (StatusCode::IM_A_TEAPOT, ProviderErrorKind::Unknown),
    ];

    for (status, expected) in cases {
        assert_eq!(OpenAiProvider::error_kind(status), expected, "{status}");
    }
}

/// Verifies that 503 is reported as overload rather than as a generic server failure.
#[test]
fn treats_service_unavailable_as_overload_not_server_error() {
    assert_eq!(
        OpenAiProvider::error_kind(StatusCode::SERVICE_UNAVAILABLE),
        ProviderErrorKind::Overloaded
    );
}

/// Verifies that the upstream message is used when the body carries one.
#[test]
fn reads_the_provider_message_from_the_body() {
    let body = json!({"error": {"message": "you are out of quota"}});

    assert_eq!(
        OpenAiProvider::provider_message(&body),
        "you are out of quota"
    );
}

/// Verifies that a body without a usable message falls back rather than panicking.
#[test]
fn falls_back_when_the_body_carries_no_message() {
    for body in [
        json!({}),
        json!({"error": {}}),
        json!({"error": {"message": 7}}),
    ] {
        assert_eq!(
            OpenAiProvider::provider_message(&body),
            "OpenAI returned an unsuccessful response"
        );
    }
}

/// Verifies that chat completions use the native OpenAI endpoint.
#[test]
fn builds_the_chat_completions_endpoint() {
    let provider = OpenAiProvider::new(OpenAiProviderConfiguration {
        base_url: "https://example.test/v1/".to_owned(),
        api_version: None,
        api_key: "key".to_owned(),
        timeout: Duration::from_secs(1),
    });

    assert_eq!(
        provider.endpoint(),
        "https://example.test/v1/chat/completions"
    );
}

/// Verifies that native Responses API calls use the dedicated endpoint.
#[test]
fn builds_the_responses_endpoint() {
    let provider = OpenAiProvider::new(OpenAiProviderConfiguration {
        base_url: "https://example.test/v1/".to_owned(),
        api_version: None,
        api_key: "key".to_owned(),
        timeout: Duration::from_secs(1),
    });

    assert_eq!(
        provider.response_endpoint(),
        "https://example.test/v1/responses"
    );
}

/// Verifies that Decisions API calls use the native OpenAI endpoint.
#[test]
fn builds_the_decisions_endpoint() {
    let provider = OpenAiProvider::new(OpenAiProviderConfiguration {
        base_url: "https://example.test/v1/".to_owned(),
        api_version: None,
        api_key: "key".to_owned(),
        timeout: Duration::from_secs(1),
    });

    assert_eq!(
        provider.decision_endpoint(),
        "https://example.test/v1/decisions"
    );
}

/// Verifies that embeddings use the native OpenAI endpoint.
#[test]
fn builds_the_embeddings_endpoint() {
    let provider = OpenAiProvider::new(OpenAiProviderConfiguration {
        base_url: "https://example.test/v1/".to_owned(),
        api_version: None,
        api_key: "key".to_owned(),
        timeout: Duration::from_secs(1),
    });

    assert_eq!(
        provider.embedding_endpoint(),
        "https://example.test/v1/embeddings"
    );
}

#[test]
fn forces_usage_on_streaming_requests() {
    let request: ChatCompletionRequest = serde_json::from_value(json!({
        "model": "gpt-4o-mini",
        "messages": [{"role": "user", "content": "hello"}],
        "stream_options": {"include_usage": false, "custom": true}
    }))
    .unwrap();

    let request = OpenAiProvider::prepare_streaming_request(&request);

    assert_eq!(request.stream, Some(true));
    assert_eq!(
        request.stream_options.as_ref().unwrap()["include_usage"],
        true
    );
    assert_eq!(request.stream_options.as_ref().unwrap()["custom"], true);
}

#[test]
fn forces_native_responses_streaming() {
    let request: ResponseRequest = serde_json::from_value(json!({
        "model": "gpt-4o-mini",
        "input": "hello",
        "stream": false
    }))
    .unwrap();

    let request = OpenAiProvider::prepare_response_streaming_request(&request);

    assert_eq!(request.stream, Some(true));
}

#[test]
fn decodes_an_sse_frame_only_after_the_delimiter_arrives() {
    let mut buffer = b"data: {\"value\":1}\r\n".to_vec();
    assert!(matches!(
        OpenAiProvider::decode_sse_frame(&mut buffer).unwrap(),
        DecodedSseFrame::IncompleteData
    ));

    buffer.extend_from_slice(b"\r\n");
    let DecodedSseFrame::CompleteData(data) =
        OpenAiProvider::decode_sse_frame(&mut buffer).unwrap()
    else {
        panic!("expected an SSE data frame");
    };

    assert_eq!(data, "{\"value\":1}");
    assert!(buffer.is_empty());
}

#[test]
fn turns_a_usage_chunk_into_delta_and_usage_events() {
    let data = json!({
        "id": "chatcmpl-test",
        "object": "chat.completion.chunk",
        "created": 1_789_156_800_u64,
        "model": "gpt-4o-mini",
        "choices": [],
        "usage": {
            "prompt_tokens": 5,
            "completion_tokens": 1,
            "total_tokens": 6
        }
    })
    .to_string();

    let mut events = OpenAiProvider::provider_events(&data).unwrap();

    assert!(matches!(
        events.pop_front(),
        Some(ChatCompletionStreamEvent::Delta(_))
    ));
    let Some(ChatCompletionStreamEvent::Usage(total_tokens)) = events.pop_front() else {
        panic!("expected a usage event");
    };
    assert_eq!(total_tokens, 6);
    assert!(events.is_empty());
}

#[test]
fn turns_done_marker_into_done_event() {
    let mut events = OpenAiProvider::provider_events("[DONE]").unwrap();

    assert!(matches!(
        events.pop_front(),
        Some(ChatCompletionStreamEvent::Done)
    ));
    assert!(events.is_empty());
}

#[tokio::test]
async fn streams_openai_chunks_and_forces_usage_in_the_upstream_request() {
    let captured_request = Arc::new(Mutex::new(Value::Null));
    let app = Router::new()
        .route(
            "/chat/completions",
            post(
                |State(captured): State<Arc<Mutex<Value>>>, Json(request): Json<Value>| async move {
                    *captured.lock().unwrap() = request;
                    let body = stream::iter([
                        Ok::<Bytes, Infallible>(Bytes::from_static(
                            br#"data: {"id":"chatcmpl-test","object":"chat.completion.chunk","created":1789156800,"model":"gpt-4o-mini","cho"#,
                        )),
                        Ok::<Bytes, Infallible>(Bytes::from_static(
                            br#"ices":[{"index":0,"delta":{"content":"hello"},"finish_reason":null}]}

data: {"id":"chatcmpl-test","object":"chat.completion.chunk","created":1789156800,"model":"gpt-4o-mini","choices":[],"usage":{"prompt_tokens":5,"completion_tokens":1,"total_tokens":6}}

data: [DONE]

"#,
                        )),
                    ]);
                    Response::builder()
                        .header(CONTENT_TYPE, "text/event-stream")
                        .body(Body::from_stream(body))
                        .unwrap()
                },
            ),
        )
        .with_state(Arc::clone(&captured_request));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    let provider = OpenAiProvider::new(OpenAiProviderConfiguration {
        base_url: format!("http://{address}"),
        api_version: None,
        api_key: "test-key".to_owned(),
        timeout: Duration::from_secs(1),
    });
    let request: ChatCompletionRequest = serde_json::from_value(json!({
        "model": "gpt-4o-mini",
        "messages": [{"role": "user", "content": "hello"}],
        "stream": true,
        "stream_options": {"include_usage": false}
    }))
    .unwrap();

    let mut events = provider.chat_completion_stream(&request).await.unwrap();

    let Some(Ok(ChatCompletionStreamEvent::Delta(chunk))) = events.next().await else {
        panic!("expected the content chunk");
    };
    assert_eq!(chunk.choices[0].delta["content"], "hello");
    assert!(matches!(
        events.next().await,
        Some(Ok(ChatCompletionStreamEvent::Delta(_)))
    ));
    let Some(Ok(ChatCompletionStreamEvent::Usage(total_tokens))) = events.next().await else {
        panic!("expected the usage event");
    };
    assert_eq!(total_tokens, 6);
    assert!(matches!(
        events.next().await,
        Some(Ok(ChatCompletionStreamEvent::Done))
    ));
    assert!(events.next().await.is_none());

    let captured_request = captured_request.lock().unwrap();
    assert_eq!(captured_request["stream"], true);
    assert_eq!(captured_request["stream_options"]["include_usage"], true);
    server.abort();
}

/// Verifies that a buffered Responses API request is forwarded and decoded.
#[tokio::test]
async fn creates_a_buffered_openai_response() {
    let captured_request = Arc::new(Mutex::new(Value::Null));
    let app = Router::new()
        .route(
            "/responses",
            post(
                |State(captured): State<Arc<Mutex<Value>>>, Json(request): Json<Value>| async move {
                    *captured.lock().unwrap() = request;
                    Json(json!({
                        "id": "resp_test",
                        "object": "response",
                        "created_at": 1_789_156_800_u64,
                        "status": "completed",
                        "model": "gpt-4o-mini",
                        "output": [{
                            "type": "message",
                            "role": "assistant",
                            "content": [{"type": "output_text", "text": "hello"}]
                        }],
                        "usage": {
                            "input_tokens": 5,
                            "output_tokens": 1,
                            "total_tokens": 6
                        }
                    }))
                },
            ),
        )
        .with_state(Arc::clone(&captured_request));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    let provider = OpenAiProvider::new(OpenAiProviderConfiguration {
        base_url: format!("http://{address}"),
        api_version: None,
        api_key: "test-key".to_owned(),
        timeout: Duration::from_secs(1),
    });
    let request: ResponseRequest = serde_json::from_value(json!({
        "model": "gpt-4o-mini",
        "input": "hello",
        "timeout": 1,
        "model_fallbacks": ["gpt-4o"]
    }))
    .unwrap();

    let response = provider.response(&request).await.unwrap();

    assert_eq!(response.id, "resp_test");
    assert_eq!(response.total_tokens(), Some(6));
    let captured_request = captured_request.lock().unwrap();
    assert_eq!(captured_request["model"], "gpt-4o-mini");
    assert_eq!(captured_request["input"], "hello");
    assert!(captured_request.get("timeout").is_none());
    assert!(captured_request.get("model_fallbacks").is_none());
    server.abort();
}

/// Verifies that a Decisions API request is forwarded and its typed result is decoded.
#[tokio::test]
async fn creates_an_openai_decision() {
    let captured_request = Arc::new(Mutex::new(Value::Null));
    let app = Router::new()
        .route(
            "/decisions",
            post(
                |State(captured): State<Arc<Mutex<Value>>>, Json(request): Json<Value>| async move {
                    *captured.lock().unwrap() = request;
                    Json(json!({
                        "model": "gpt-6-luna",
                        "answers": [{
                            "type": "predicate",
                            "name": "damaged",
                            "probability": 0.95
                        }],
                        "usage": {
                            "input_tokens": 42,
                            "input_tokens_details": {"cached_tokens": 0},
                            "output_tokens": 0,
                            "total_tokens": 42
                        }
                    }))
                },
            ),
        )
        .with_state(Arc::clone(&captured_request));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    let provider = OpenAiProvider::new(OpenAiProviderConfiguration {
        base_url: format!("http://{address}"),
        api_version: None,
        api_key: "test-key".to_owned(),
        timeout: Duration::from_secs(1),
    });
    let request: DecisionRequest = serde_json::from_value(json!({
        "model": "gpt-6-luna",
        "input": "The package arrived with a broken screen.",
        "questions": [{
            "type": "predicate",
            "name": "damaged",
            "instructions": "Does the customer report a damaged item?"
        }],
        "timeout": 1,
        "model_fallbacks": ["decision-fallback"]
    }))
    .unwrap();

    let response = provider.decision(&request).await.unwrap();

    assert_eq!(response.model, "gpt-6-luna");
    assert_eq!(response.answers[0]["name"], "damaged");
    assert_eq!(response.total_tokens(), 42);
    let captured_request = captured_request.lock().unwrap();
    assert_eq!(captured_request["model"], "gpt-6-luna");
    assert_eq!(
        captured_request["input"],
        "The package arrived with a broken screen."
    );
    assert_eq!(captured_request["questions"][0]["name"], "damaged");
    assert!(captured_request.get("timeout").is_none());
    assert!(captured_request.get("model_fallbacks").is_none());
    server.abort();
}

/// Verifies that an embeddings request is forwarded and its vector and usage are decoded.
#[tokio::test]
async fn creates_openai_embeddings() {
    let captured_request = Arc::new(Mutex::new(Value::Null));
    let app = Router::new()
        .route(
            "/embeddings",
            post(
                |State(captured): State<Arc<Mutex<Value>>>, Json(request): Json<Value>| async move {
                    *captured.lock().unwrap() = request;
                    Json(json!({
                        "object": "list",
                        "data": [{
                            "object": "embedding",
                            "embedding": [0.1, -0.2, 0.3],
                            "index": 0
                        }],
                        "model": "text-embedding-3-small",
                        "usage": {
                            "prompt_tokens": 3,
                            "total_tokens": 3
                        }
                    }))
                },
            ),
        )
        .with_state(Arc::clone(&captured_request));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    let provider = OpenAiProvider::new(OpenAiProviderConfiguration {
        base_url: format!("http://{address}"),
        api_version: None,
        api_key: "test-key".to_owned(),
        timeout: Duration::from_secs(1),
    });
    let request: EmbeddingRequest = serde_json::from_value(json!({
        "model": "text-embedding-3-small",
        "input": ["hello", "world"],
        "dimensions": 3,
        "encoding_format": "float",
        "timeout": 1,
        "model_fallbacks": ["text-embedding-3-large"]
    }))
    .unwrap();

    let response = provider.embedding(&request).await.unwrap();

    assert_eq!(response.object, "list");
    assert_eq!(response.data.len(), 1);
    assert_eq!(response.total_tokens(), 3);
    let captured_request = captured_request.lock().unwrap();
    assert_eq!(captured_request["model"], "text-embedding-3-small");
    assert_eq!(captured_request["input"], json!(["hello", "world"]));
    assert_eq!(captured_request["dimensions"], 3);
    assert_eq!(captured_request["encoding_format"], "float");
    assert!(captured_request.get("timeout").is_none());
    assert!(captured_request.get("model_fallbacks").is_none());
    server.abort();
}

/// Verifies that native Responses API events survive arbitrary HTTP chunk boundaries.
#[tokio::test]
async fn streams_native_openai_response_events() {
    let captured_request = Arc::new(Mutex::new(Value::Null));
    let app = Router::new()
        .route(
            "/responses",
            post(
                |State(captured): State<Arc<Mutex<Value>>>, Json(request): Json<Value>| async move {
                    *captured.lock().unwrap() = request;
                    let body = stream::iter([
                        Ok::<Bytes, Infallible>(Bytes::from_static(
                            br#"data: {"type":"response.created","sequence_number":0,"response":{"id":"resp-test","status":"in_progress"}}

data: {"type":"response.output_text.del"#,
                        )),
                        Ok::<Bytes, Infallible>(Bytes::from_static(
                            br#"ta","sequence_number":1,"delta":"hello"}

data: {"type":"response.completed","sequence_number":2,"response":{"id":"resp-test","status":"completed","usage":{"input_tokens":5,"output_tokens":1,"total_tokens":6}}}

"#,
                        )),
                    ]);
                    Response::builder()
                        .header(CONTENT_TYPE, "text/event-stream")
                        .body(Body::from_stream(body))
                        .unwrap()
                },
            ),
        )
        .with_state(Arc::clone(&captured_request));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    let provider = OpenAiProvider::new(OpenAiProviderConfiguration {
        base_url: format!("http://{address}"),
        api_version: None,
        api_key: "test-key".to_owned(),
        timeout: Duration::from_secs(1),
    });
    let request: ResponseRequest = serde_json::from_value(json!({
        "model": "gpt-4o-mini",
        "input": "hello",
        "stream": false,
        "timeout": 1,
        "model_fallbacks": ["gpt-4o"]
    }))
    .unwrap();

    let mut events = provider.response_stream(&request).await.unwrap();

    let created = events.next().await.unwrap().unwrap();
    assert_eq!(created.event["type"], "response.created");
    assert_eq!(created.total_tokens, None);
    let delta = events.next().await.unwrap().unwrap();
    assert_eq!(delta.event["type"], "response.output_text.delta");
    assert_eq!(delta.event["delta"], "hello");
    assert_eq!(delta.total_tokens, None);
    let completed = events.next().await.unwrap().unwrap();
    assert_eq!(completed.event["type"], "response.completed");
    assert_eq!(completed.event["response"]["usage"]["total_tokens"], 6);
    assert_eq!(completed.total_tokens, Some(6));
    assert!(events.next().await.is_none());

    let captured_request = captured_request.lock().unwrap();
    assert_eq!(captured_request["stream"], true);
    assert!(captured_request.get("timeout").is_none());
    assert!(captured_request.get("model_fallbacks").is_none());
    server.abort();
}

#[test]
fn rejects_a_response_stream_event_without_a_type() {
    let error = OpenAiProvider::response_stream_event(r#"{"delta":"hello"}"#).unwrap_err();

    assert_eq!(
        error.message,
        "OpenAI Responses API stream event did not include a type"
    );
}

#[test]
fn rejects_a_response_stream_event_with_invalid_usage() {
    let error = OpenAiProvider::response_stream_event(
        r#"{"type":"response.completed","response":{"usage":{"total_tokens":"six"}}}"#,
    )
    .unwrap_err();

    assert_eq!(
        error.message,
        "OpenAI Responses API stream usage did not include a valid total_tokens value"
    );
}

/// Verifies that Responses API failures use the common provider error mapping.
#[tokio::test]
async fn maps_an_openai_response_failure() {
    let app = Router::new().route(
        "/responses",
        post(|| async {
            (
                StatusCode::TOO_MANY_REQUESTS,
                Json(json!({"error": {"message": "rate limit reached"}})),
            )
        }),
    );
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    let provider = OpenAiProvider::new(OpenAiProviderConfiguration {
        base_url: format!("http://{address}"),
        api_version: None,
        api_key: "test-key".to_owned(),
        timeout: Duration::from_secs(1),
    });
    let request: ResponseRequest = serde_json::from_value(json!({
        "model": "gpt-4o-mini",
        "input": "hello"
    }))
    .unwrap();

    let error = provider.response(&request).await.unwrap_err();

    assert_eq!(error.kind, ProviderErrorKind::RateLimit);
    assert_eq!(error.status, Some(StatusCode::TOO_MANY_REQUESTS.as_u16()));
    assert_eq!(error.message, "rate limit reached");
    server.abort();
}

/// Verifies that Decisions API failures use the common provider error mapping.
#[tokio::test]
async fn maps_an_openai_decision_failure() {
    let app = Router::new().route(
        "/decisions",
        post(|| async {
            (
                StatusCode::BAD_REQUEST,
                Json(json!({"error": {"message": "invalid decision question"}})),
            )
        }),
    );
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    let provider = OpenAiProvider::new(OpenAiProviderConfiguration {
        base_url: format!("http://{address}"),
        api_version: None,
        api_key: "test-key".to_owned(),
        timeout: Duration::from_secs(1),
    });
    let request: DecisionRequest = serde_json::from_value(json!({
        "model": "gpt-6-luna",
        "input": "hello",
        "questions": [{
            "type": "predicate",
            "name": "valid",
            "instructions": "Is this input valid?"
        }]
    }))
    .unwrap();

    let error = provider.decision(&request).await.unwrap_err();

    assert_eq!(error.kind, ProviderErrorKind::InvalidRequest);
    assert_eq!(error.status, Some(StatusCode::BAD_REQUEST.as_u16()));
    assert_eq!(error.message, "invalid decision question");
    server.abort();
}

/// Verifies that embeddings failures use the common provider error mapping.
#[tokio::test]
async fn maps_an_openai_embeddings_failure() {
    let app = Router::new().route(
        "/embeddings",
        post(|| async {
            (
                StatusCode::BAD_REQUEST,
                Json(json!({"error": {"message": "invalid embedding input"}})),
            )
        }),
    );
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    let provider = OpenAiProvider::new(OpenAiProviderConfiguration {
        base_url: format!("http://{address}"),
        api_version: None,
        api_key: "test-key".to_owned(),
        timeout: Duration::from_secs(1),
    });
    let request: EmbeddingRequest = serde_json::from_value(json!({
        "model": "text-embedding-3-small",
        "input": "hello"
    }))
    .unwrap();

    let error = provider.embedding(&request).await.unwrap_err();

    assert_eq!(error.kind, ProviderErrorKind::InvalidRequest);
    assert_eq!(error.status, Some(StatusCode::BAD_REQUEST.as_u16()));
    assert_eq!(error.message, "invalid embedding input");
    server.abort();
}
