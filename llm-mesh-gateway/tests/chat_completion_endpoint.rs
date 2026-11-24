use async_trait::async_trait;
use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use futures_util::{StreamExt, stream};
use llm_mesh_gateway::{
    api::v1::models::{
        ChatCompletionChunk, ChatCompletionChunkChoice, ChatCompletionRequest,
        ChatCompletionResponse, DecisionRequest, DecisionResponse, DecisionUsage, EmbeddingData,
        EmbeddingRequest, EmbeddingResponse, EmbeddingUsage, EmbeddingVector, ModelResponse,
        ResponseRequest,
    },
    app_state::AppState,
    providers::{
        ChatCompletionEventStream, ChatCompletionStreamEvent, Provider, ProviderError,
        ProviderErrorKind, ProviderId, ProviderRegistry, ResponseEventStream, ResponseStreamEvent,
    },
    routes::router,
    services::{
        ApiKeyAuthenticationService, ClientApiKeyHash, ClientAuthenticationRecord,
        ClientIdentitySnapshot, ClientStatus, InMemoryClientIdentityProvider,
        InMemoryModelCatalogProvider, InMemoryModelRoutingProvider, ModelCatalogSnapshot,
        ModelRoutingPolicyService, ModelRoutingSnapshot, RateLimitError, RateLimitService,
        RequestLimitContext, RequestLimitError, RouteTarget, UsageLimitService, no_rate_limits,
    },
};
use serde_json::json;
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};
use tower::ServiceExt;
use uuid::Uuid;

const TEST_API_KEY: &str = "llm_mesh_test_client_key";

struct TestUsageLimitService {
    tracked_tokens: Arc<AtomicU64>,
}

#[async_trait]
impl UsageLimitService for TestUsageLimitService {
    async fn validate_limits(
        &self,
        _client_id: Uuid,
    ) -> Result<Option<RequestLimitContext>, RequestLimitError> {
        Ok(Some(RequestLimitContext {
            policy_id: "test-policy".to_owned(),
            period_hours: 24,
        }))
    }

    async fn update_usage(
        &self,
        _context: &RequestLimitContext,
        tokens: u64,
    ) -> Result<(), RequestLimitError> {
        self.tracked_tokens.store(tokens, Ordering::SeqCst);
        Ok(())
    }

    async fn check_readiness(&self) -> Result<(), RequestLimitError> {
        Ok(())
    }
}

#[derive(Default)]
struct TestProvider {
    fail_decision: bool,
    fail_embedding: bool,
}

#[async_trait]
impl Provider for TestProvider {
    fn id(&self) -> ProviderId {
        ProviderId::OpenAi
    }

    async fn chat_completion(
        &self,
        request: &ChatCompletionRequest,
    ) -> Result<ChatCompletionResponse, ProviderError> {
        Ok(ChatCompletionResponse {
            id: "chatcmpl-test".to_owned(),
            object: "chat.completion".to_owned(),
            created: 1_789_156_800,
            model: request.model.clone(),
            choices: vec![json!({
                "index": 0,
                "message": {"role": "assistant", "content": "hello"},
                "finish_reason": "stop"
            })],
            usage: Some(json!({
                "prompt_tokens": 5,
                "completion_tokens": 1,
                "total_tokens": 6
            })),
            system_fingerprint: None,
            service_tier: None,
            extra: Default::default(),
        })
    }

    async fn chat_completion_stream(
        &self,
        request: &ChatCompletionRequest,
    ) -> Result<ChatCompletionEventStream, ProviderError> {
        let chunk = ChatCompletionChunk {
            id: "chatcmpl-test".to_owned(),
            object: "chat.completion.chunk".to_owned(),
            created: 1_789_156_800,
            model: request.model.clone(),
            choices: vec![ChatCompletionChunkChoice {
                index: 0,
                delta: json!({"content": "hello"}),
                finish_reason: None,
                logprobs: None,
                extra: Default::default(),
            }],
            usage: Some(json!({
                "prompt_tokens": 5,
                "completion_tokens": 1,
                "total_tokens": 6
            })),
            system_fingerprint: None,
            service_tier: None,
            extra: Default::default(),
        };
        Ok(stream::iter([
            Ok(ChatCompletionStreamEvent::Delta(Box::new(chunk))),
            Ok(ChatCompletionStreamEvent::Usage(6)),
            Ok(ChatCompletionStreamEvent::Done),
        ])
        .boxed())
    }

    async fn decision(&self, request: &DecisionRequest) -> Result<DecisionResponse, ProviderError> {
        if self.fail_decision {
            return Err(ProviderError::new(
                ProviderErrorKind::InvalidRequest,
                ProviderId::OpenAi,
                Some(400),
                "invalid decision input",
            ));
        }

        Ok(DecisionResponse {
            model: request.model.clone(),
            answers: vec![json!({
                "type": "predicate",
                "name": "damaged",
                "probability": 0.95
            })],
            usage: DecisionUsage {
                input_tokens: 5,
                output_tokens: 0,
                total_tokens: 5,
                extra: Default::default(),
            },
            extra: Default::default(),
        })
    }

    async fn embedding(
        &self,
        request: &EmbeddingRequest,
    ) -> Result<EmbeddingResponse, ProviderError> {
        if self.fail_embedding {
            return Err(ProviderError::new(
                ProviderErrorKind::InvalidRequest,
                ProviderId::OpenAi,
                Some(400),
                "invalid embedding input",
            ));
        }

        Ok(EmbeddingResponse {
            object: "list".to_owned(),
            data: vec![EmbeddingData {
                object: "embedding".to_owned(),
                embedding: EmbeddingVector::Float(vec![0.1, -0.2, 0.3]),
                index: 0,
                extra: Default::default(),
            }],
            model: request.model.clone(),
            usage: EmbeddingUsage {
                prompt_tokens: 2,
                total_tokens: 2,
                extra: Default::default(),
            },
            extra: Default::default(),
        })
    }

    async fn response(&self, request: &ResponseRequest) -> Result<ModelResponse, ProviderError> {
        Ok(ModelResponse {
            id: "resp-test".to_owned(),
            object: "response".to_owned(),
            created_at: 1_789_156_800,
            status: "completed".to_owned(),
            model: request.model.clone(),
            output: vec![json!({
                "type": "message",
                "role": "assistant",
                "content": [{"type": "output_text", "text": "hello"}]
            })],
            error: None,
            incomplete_details: None,
            usage: Some(json!({
                "input_tokens": 5,
                "output_tokens": 1,
                "total_tokens": 6
            })),
            extra: Default::default(),
        })
    }

    async fn response_stream(
        &self,
        request: &ResponseRequest,
    ) -> Result<ResponseEventStream, ProviderError> {
        Ok(stream::iter([
            Ok(ResponseStreamEvent {
                event: json!({
                    "type": "response.created",
                    "sequence_number": 0,
                    "response": {
                        "id": "resp-test",
                        "status": "in_progress",
                        "model": request.model
                    }
                }),
                total_tokens: None,
            }),
            Ok(ResponseStreamEvent {
                event: json!({
                    "type": "response.output_text.delta",
                    "sequence_number": 1,
                    "item_id": "msg-test",
                    "output_index": 0,
                    "content_index": 0,
                    "delta": "hello"
                }),
                total_tokens: None,
            }),
            Ok(ResponseStreamEvent {
                event: json!({
                    "type": "response.completed",
                    "sequence_number": 2,
                    "response": {
                        "id": "resp-test",
                        "status": "completed",
                        "model": request.model,
                        "usage": {
                            "input_tokens": 5,
                            "output_tokens": 1,
                            "total_tokens": 6
                        }
                    }
                }),
                total_tokens: Some(6),
            }),
        ])
        .boxed())
    }
}

/// Rejects every request with the given rate-limit error.
struct RejectingRateLimitService(fn() -> RateLimitError);

#[async_trait]
impl RateLimitService for RejectingRateLimitService {
    async fn check(&self, _client_id: Uuid) -> Result<(), RateLimitError> {
        Err((self.0)())
    }
}

fn test_provider_registry() -> Arc<ProviderRegistry> {
    Arc::new(ProviderRegistry::new([
        Arc::new(TestProvider::default()) as Arc<dyn Provider>
    ]))
}

fn test_app_state() -> (AppState, Arc<AtomicU64>) {
    app_state_with(test_provider_registry(), no_rate_limits())
}

/// Builds the chat fixture over a caller-supplied registry and rate-limit service.
fn app_state_with(
    providers: Arc<ProviderRegistry>,
    rate_limit_service: Arc<dyn RateLimitService>,
) -> (AppState, Arc<AtomicU64>) {
    let tracked_tokens = Arc::new(AtomicU64::new(0));
    let identities = ClientIdentitySnapshot::new([(
        ClientApiKeyHash::from_api_key(TEST_API_KEY),
        ClientAuthenticationRecord {
            id: Uuid::from_u128(1),
            name: "test-client".to_owned(),
            client_type: "service".to_owned(),
            status: ClientStatus::Active,
            expires_at: None,
            revoked_at: None,
        },
    )]);
    let identity_provider = Arc::new(InMemoryClientIdentityProvider::new(identities));
    let known_models = ModelCatalogSnapshot::new([
        (
            "gpt-4o-mini".to_owned(),
            RouteTarget {
                provider: ProviderId::OpenAi,
                provider_model: "gpt-4o-mini".to_owned(),
            },
            1_789_156_800,
        ),
        (
            "text-embedding-3-small".to_owned(),
            RouteTarget {
                provider: ProviderId::OpenAi,
                provider_model: "text-embedding-3-small".to_owned(),
            },
            1_789_156_800,
        ),
        (
            "gpt-6-luna".to_owned(),
            RouteTarget {
                provider: ProviderId::OpenAi,
                provider_model: "gpt-6-luna".to_owned(),
            },
            1_789_156_800,
        ),
    ]);
    let model_routes = ModelRoutingSnapshot::new([
        (
            "generation-default".to_owned(),
            RouteTarget {
                provider: ProviderId::OpenAi,
                provider_model: "gpt-4o-mini".to_owned(),
            },
        ),
        (
            "embed-default".to_owned(),
            RouteTarget {
                provider: ProviderId::OpenAi,
                provider_model: "text-embedding-3-small".to_owned(),
            },
        ),
        (
            "decision-default".to_owned(),
            RouteTarget {
                provider: ProviderId::OpenAi,
                provider_model: "gpt-6-luna".to_owned(),
            },
        ),
    ]);
    let policy_service = ModelRoutingPolicyService::new(
        Arc::new(InMemoryModelRoutingProvider::new(model_routes)),
        Arc::new(InMemoryModelCatalogProvider::new(known_models)),
    );
    let state = AppState::new(
        Arc::new(ApiKeyAuthenticationService::new(identity_provider)),
        Arc::new(policy_service),
        Arc::new(TestUsageLimitService {
            tracked_tokens: Arc::clone(&tracked_tokens),
        }),
        rate_limit_service,
        providers,
    );

    (state, tracked_tokens)
}

#[tokio::test]
async fn returns_provider_response() {
    let (state, tracked_tokens) = test_app_state();
    let request = Request::post("/v1/chat/completions")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {TEST_API_KEY}"))
        .body(Body::from(
            json!({
                "model": "generation-default",
                "messages": [{"role": "user", "content": "hello"}]
            })
            .to_string(),
        ))
        .unwrap();
    let response = router(state).oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(tracked_tokens.load(Ordering::SeqCst), 6);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["object"], "chat.completion");
    assert_eq!(body["model"], "generation-default");
    assert_eq!(body["choices"][0]["message"]["content"], "hello");
}

#[tokio::test]
async fn returns_decision_response_and_tracks_usage() {
    let (state, tracked_tokens) = test_app_state();
    let request = Request::post("/v1/decisions")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {TEST_API_KEY}"))
        .body(Body::from(
            json!({
                "model": "decision-default",
                "input": "The package arrived with a broken screen.",
                "questions": [{
                    "type": "predicate",
                    "name": "damaged",
                    "instructions": "Does the customer report a damaged item?"
                }]
            })
            .to_string(),
        ))
        .unwrap();

    let response = router(state).oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(tracked_tokens.load(Ordering::SeqCst), 5);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["model"], "decision-default");
    assert_eq!(body["answers"][0]["name"], "damaged");
    assert_eq!(body["answers"][0]["probability"], 0.95);
    assert_eq!(body["usage"]["total_tokens"], 5);
}

#[tokio::test]
async fn returns_decision_provider_error_without_tracking_usage() {
    let providers = Arc::new(ProviderRegistry::new([Arc::new(TestProvider {
        fail_decision: true,
        ..Default::default()
    }) as Arc<dyn Provider>]));
    let (state, tracked_tokens) = app_state_with(providers, no_rate_limits());
    let request = Request::post("/v1/decisions")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {TEST_API_KEY}"))
        .body(Body::from(
            json!({
                "model": "decision-default",
                "input": "hello",
                "questions": [{
                    "type": "predicate",
                    "name": "valid",
                    "instructions": "Is this input valid?"
                }]
            })
            .to_string(),
        ))
        .unwrap();

    let response = router(state).oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert_eq!(tracked_tokens.load(Ordering::SeqCst), 0);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["error"]["message"], "invalid decision input");
}

#[tokio::test]
async fn returns_embedding_response_and_tracks_usage() {
    let (state, tracked_tokens) = test_app_state();
    let request = Request::post("/v1/embeddings")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {TEST_API_KEY}"))
        .body(Body::from(
            json!({
                "model": "embed-default",
                "input": "hello"
            })
            .to_string(),
        ))
        .unwrap();

    let response = router(state).oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(tracked_tokens.load(Ordering::SeqCst), 2);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["object"], "list");
    assert_eq!(body["model"], "embed-default");
    assert_eq!(body["data"][0]["embedding"], json!([0.1, -0.2, 0.3]));
    assert_eq!(body["usage"]["total_tokens"], 2);
}

#[tokio::test]
async fn rejects_invalid_embedding_input() {
    let (state, tracked_tokens) = test_app_state();
    let request = Request::post("/v1/embeddings")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {TEST_API_KEY}"))
        .body(Body::from(
            json!({
                "model": "text-embedding-3-small",
                "input": ""
            })
            .to_string(),
        ))
        .unwrap();

    let response = router(state).oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert_eq!(tracked_tokens.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn rejects_unknown_embedding_model() {
    let (state, tracked_tokens) = test_app_state();
    let request = Request::post("/v1/embeddings")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {TEST_API_KEY}"))
        .body(Body::from(
            json!({
                "model": "unknown-embedding-model",
                "input": "hello"
            })
            .to_string(),
        ))
        .unwrap();

    let response = router(state).oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert_eq!(tracked_tokens.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn returns_service_unavailable_when_embedding_provider_is_not_configured() {
    let (state, tracked_tokens) =
        app_state_with(Arc::new(ProviderRegistry::default()), no_rate_limits());
    let request = Request::post("/v1/embeddings")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {TEST_API_KEY}"))
        .body(Body::from(
            json!({
                "model": "text-embedding-3-small",
                "input": "hello"
            })
            .to_string(),
        ))
        .unwrap();

    let response = router(state).oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(tracked_tokens.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn returns_embedding_provider_error() {
    let providers = Arc::new(ProviderRegistry::new([Arc::new(TestProvider {
        fail_embedding: true,
        ..Default::default()
    }) as Arc<dyn Provider>]));
    let (state, tracked_tokens) = app_state_with(providers, no_rate_limits());
    let request = Request::post("/v1/embeddings")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {TEST_API_KEY}"))
        .body(Body::from(
            json!({
                "model": "text-embedding-3-small",
                "input": "hello"
            })
            .to_string(),
        ))
        .unwrap();

    let response = router(state).oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert_eq!(tracked_tokens.load(Ordering::SeqCst), 0);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["error"]["message"], "invalid embedding input");
}

#[tokio::test]
async fn returns_buffered_model_response() {
    let (state, tracked_tokens) = test_app_state();
    let request = Request::post("/v1/responses")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {TEST_API_KEY}"))
        .body(Body::from(
            json!({
                "model": "generation-default",
                "input": "hello"
            })
            .to_string(),
        ))
        .unwrap();

    let response = router(state).oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(tracked_tokens.load(Ordering::SeqCst), 6);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["object"], "response");
    assert_eq!(body["model"], "generation-default");
    assert_eq!(body["output"][0]["content"][0]["text"], "hello");
}

#[tokio::test]
async fn returns_native_response_stream_as_sse_and_tracks_usage() {
    let (state, tracked_tokens) = test_app_state();
    let request = Request::post("/v1/responses")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {TEST_API_KEY}"))
        .body(Body::from(
            json!({
                "model": "generation-default",
                "input": "hello",
                "stream": true
            })
            .to_string(),
        ))
        .unwrap();

    let response = router(state).oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["content-type"], "text/event-stream");
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body = String::from_utf8(body.to_vec()).unwrap();
    assert!(body.contains("event: response.created"));
    assert!(body.contains("event: response.output_text.delta"));
    assert!(body.contains("\"delta\":\"hello\""));
    assert!(body.contains("event: response.completed"));
    assert!(body.contains("\"model\":\"generation-default\""));
    assert!(!body.contains("\"model\":\"gpt-4o-mini\""));
    assert!(!body.contains("[DONE]"));
    assert_eq!(tracked_tokens.load(Ordering::SeqCst), 6);
}

#[tokio::test]
async fn returns_provider_stream_as_sse_and_tracks_usage() {
    let (state, tracked_tokens) = test_app_state();
    let request = Request::post("/v1/chat/completions")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {TEST_API_KEY}"))
        .body(Body::from(
            json!({
                "model": "generation-default",
                "messages": [{"role": "user", "content": "hello"}],
                "stream": true
            })
            .to_string(),
        ))
        .unwrap();

    let response = router(state).oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["content-type"], "text/event-stream");
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body = String::from_utf8(body.to_vec()).unwrap();
    assert!(body.contains("\"object\":\"chat.completion.chunk\""));
    assert!(body.contains("\"content\":\"hello\""));
    assert!(body.contains("\"model\":\"generation-default\""));
    assert!(!body.contains("\"model\":\"gpt-4o-mini\""));
    assert_eq!(body.matches("\"total_tokens\":6").count(), 1);
    assert!(body.ends_with("data: [DONE]\n\n"));
    assert_eq!(tracked_tokens.load(Ordering::SeqCst), 6);
}

/// Verifies that routing to a provider with no adapter reports a gateway failure, not a
/// client error. The catalog is built directly here so the snapshot can name a provider the
/// registry does not hold.
#[tokio::test]
async fn returns_service_unavailable_when_routed_provider_is_not_configured() {
    let (state, _tracked) = app_state_with(Arc::new(ProviderRegistry::default()), no_rate_limits());
    let request = Request::post("/v1/chat/completions")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {TEST_API_KEY}"))
        .body(Body::from(
            json!({
                "model": "gpt-4o-mini",
                "messages": [{"role": "user", "content": "hello"}]
            })
            .to_string(),
        ))
        .unwrap();

    let response = router(state).oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
}

fn chat_request() -> Request<Body> {
    Request::post("/v1/chat/completions")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {TEST_API_KEY}"))
        .body(Body::from(
            json!({
                "model": "gpt-4o-mini",
                "messages": [{"role": "user", "content": "hello"}]
            })
            .to_string(),
        ))
        .unwrap()
}

/// Verifies the §3.6 rejection: 429, `rate_limit_exceeded`, `Retry-After`, and no provider call.
#[tokio::test]
async fn returns_too_many_requests_when_the_rate_limit_is_exceeded() {
    let (state, tracked_tokens) = app_state_with(
        test_provider_registry(),
        Arc::new(RejectingRateLimitService(|| RateLimitError::Exceeded {
            retry_after_seconds: 7,
        })),
    );

    let response = router(state).oneshot(chat_request()).await.unwrap();

    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(response.headers()["retry-after"], "7");
    assert_eq!(tracked_tokens.load(Ordering::SeqCst), 0);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["error"]["type"], "rate_limit_error");
    assert_eq!(body["error"]["code"], "rate_limit_exceeded");
}

/// Verifies that the gateway fails closed when the rate-limit store is unreachable (§3.7).
#[tokio::test]
async fn returns_service_unavailable_when_the_rate_limit_store_is_unreachable() {
    let (state, _tracked) = app_state_with(
        test_provider_registry(),
        Arc::new(RejectingRateLimitService(|| {
            RateLimitError::Unavailable("redis down".to_owned())
        })),
    );

    let response = router(state).oneshot(chat_request()).await.unwrap();

    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert!(response.headers().get("retry-after").is_none());
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["error"]["code"], "rate_limit_store_unavailable");
}

/// Embeddings runs the same rate-limit check as chat: 429 with `Retry-After`, no provider call.
#[tokio::test]
async fn returns_too_many_requests_for_embeddings_when_the_rate_limit_is_exceeded() {
    let (state, tracked_tokens) = app_state_with(
        test_provider_registry(),
        Arc::new(RejectingRateLimitService(|| RateLimitError::Exceeded {
            retry_after_seconds: 7,
        })),
    );
    let request = Request::post("/v1/embeddings")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {TEST_API_KEY}"))
        .body(Body::from(
            json!({
                "model": "embed-default",
                "input": "hello"
            })
            .to_string(),
        ))
        .unwrap();

    let response = router(state).oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(response.headers()["retry-after"], "7");
    assert_eq!(tracked_tokens.load(Ordering::SeqCst), 0);
}

/// Decisions runs the same rate-limit check as chat: 429 with `Retry-After`, no provider call.
#[tokio::test]
async fn returns_too_many_requests_for_decisions_when_the_rate_limit_is_exceeded() {
    let (state, tracked_tokens) = app_state_with(
        test_provider_registry(),
        Arc::new(RejectingRateLimitService(|| RateLimitError::Exceeded {
            retry_after_seconds: 7,
        })),
    );
    let request = Request::post("/v1/decisions")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {TEST_API_KEY}"))
        .body(Body::from(
            json!({
                "model": "decision-default",
                "input": "The package arrived with a broken screen.",
                "questions": [{
                    "type": "predicate",
                    "name": "damaged",
                    "instructions": "Does the customer report a damaged item?"
                }]
            })
            .to_string(),
        ))
        .unwrap();

    let response = router(state).oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(response.headers()["retry-after"], "7");
    assert_eq!(tracked_tokens.load(Ordering::SeqCst), 0);
}
