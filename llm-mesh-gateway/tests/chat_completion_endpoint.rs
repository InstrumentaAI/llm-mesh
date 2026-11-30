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
        ProviderErrorKind, ProviderId, ProviderSnapshot, ResponseEventStream, ResponseStreamEvent,
    },
    routes::router,
    services::{
        ApiKeyAuthenticationService, ClientApiKeyHash, ClientAuthenticationRecord,
        ClientIdentitySnapshot, ClientStatus, InMemoryClientIdentityProvider,
        InMemoryModelCatalogProvider, InMemoryModelPermissionProvider,
        InMemoryModelRoutingProvider, InMemoryProviderService, ModelCatalogSnapshot,
        ModelPermissionEffect, ModelPermissionSnapshot, ModelRoutingPolicyService,
        ModelRoutingSnapshot, RateLimitError, RateLimitService, RequestLimitContext,
        RequestLimitError, RouteTarget, UsageLimitService, no_rate_limits,
    },
};
use serde_json::json;
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};
use tower::ServiceExt;
use uuid::Uuid;

const TEST_API_KEY: &str = "llm_mesh_test_client_key";
const PROVIDER_CONNECTION_ID: Uuid = Uuid::from_u128(10);
const FALLBACK_PROVIDER_CONNECTION_ID: Uuid = Uuid::from_u128(11);
const TEST_CLIENT_ID: Uuid = Uuid::from_u128(1);
const GENERATION_MODEL_ID: Uuid = Uuid::from_u128(2);
const EMBEDDING_MODEL_ID: Uuid = Uuid::from_u128(3);
const FALLBACK_MODEL_ID: Uuid = Uuid::from_u128(4);
const DECISION_MODEL_ID: Uuid = Uuid::from_u128(5);
const EMBEDDING_FALLBACK_MODEL_ID: Uuid = Uuid::from_u128(6);
const DECISION_FALLBACK_MODEL_ID: Uuid = Uuid::from_u128(7);

#[derive(Default)]
struct TestUsageMetrics {
    tracked_tokens: AtomicU64,
    validations: AtomicU64,
    updates: AtomicU64,
}

struct TestUsageLimitService {
    metrics: Arc<TestUsageMetrics>,
}

#[async_trait]
impl UsageLimitService for TestUsageLimitService {
    async fn validate_limits(
        &self,
        _client_id: Uuid,
    ) -> Result<Option<RequestLimitContext>, RequestLimitError> {
        self.metrics.validations.fetch_add(1, Ordering::SeqCst);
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
        self.metrics.tracked_tokens.store(tokens, Ordering::SeqCst);
        self.metrics.updates.fetch_add(1, Ordering::SeqCst);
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
    chat_failures: HashMap<String, &'static str>,
    decision_failures: HashMap<String, &'static str>,
    embedding_failures: HashMap<String, &'static str>,
    response_failures: HashMap<String, &'static str>,
    stream_open_failures: HashMap<String, &'static str>,
    response_stream_open_failures: HashMap<String, &'static str>,
    stream_body_failure_model: Option<String>,
    chat_attempts: Arc<Mutex<Vec<String>>>,
    decision_attempts: Arc<Mutex<Vec<String>>>,
    embedding_attempts: Arc<Mutex<Vec<String>>>,
    response_attempts: Arc<Mutex<Vec<String>>>,
    stream_attempts: Arc<Mutex<Vec<String>>>,
    response_stream_attempts: Arc<Mutex<Vec<String>>>,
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
        self.chat_attempts
            .lock()
            .unwrap()
            .push(request.model.clone());
        if let Some(message) = self.chat_failures.get(&request.model) {
            return Err(ProviderError::new(
                ProviderErrorKind::ProviderUnavailable,
                ProviderId::OpenAi,
                Some(503),
                *message,
            ));
        }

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
        self.stream_attempts
            .lock()
            .unwrap()
            .push(request.model.clone());
        if let Some(message) = self.stream_open_failures.get(&request.model) {
            return Err(ProviderError::new(
                ProviderErrorKind::ProviderUnavailable,
                ProviderId::OpenAi,
                Some(503),
                *message,
            ));
        }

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
        if self.stream_body_failure_model.as_deref() == Some(request.model.as_str()) {
            return Ok(stream::iter([
                Ok(ChatCompletionStreamEvent::Delta(Box::new(chunk))),
                Err(ProviderError::new(
                    ProviderErrorKind::ProviderUnavailable,
                    ProviderId::OpenAi,
                    Some(503),
                    "stream body failed",
                )),
            ])
            .boxed());
        }

        Ok(stream::iter([
            Ok(ChatCompletionStreamEvent::Delta(Box::new(chunk))),
            Ok(ChatCompletionStreamEvent::Usage(6)),
            Ok(ChatCompletionStreamEvent::Done),
        ])
        .boxed())
    }

    async fn decision(&self, request: &DecisionRequest) -> Result<DecisionResponse, ProviderError> {
        self.decision_attempts
            .lock()
            .unwrap()
            .push(request.model.clone());
        if self.fail_decision {
            return Err(ProviderError::new(
                ProviderErrorKind::InvalidRequest,
                ProviderId::OpenAi,
                Some(400),
                "invalid decision input",
            ));
        }
        if let Some(message) = self.decision_failures.get(&request.model) {
            return Err(ProviderError::new(
                ProviderErrorKind::ProviderUnavailable,
                ProviderId::OpenAi,
                Some(503),
                *message,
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
        self.embedding_attempts
            .lock()
            .unwrap()
            .push(request.model.clone());
        if self.fail_embedding {
            return Err(ProviderError::new(
                ProviderErrorKind::InvalidRequest,
                ProviderId::OpenAi,
                Some(400),
                "invalid embedding input",
            ));
        }
        if let Some(message) = self.embedding_failures.get(&request.model) {
            return Err(ProviderError::new(
                ProviderErrorKind::ProviderUnavailable,
                ProviderId::OpenAi,
                Some(503),
                *message,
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
        self.response_attempts
            .lock()
            .unwrap()
            .push(request.model.clone());
        if let Some(message) = self.response_failures.get(&request.model) {
            return Err(ProviderError::new(
                ProviderErrorKind::ProviderUnavailable,
                ProviderId::OpenAi,
                Some(503),
                *message,
            ));
        }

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
        self.response_stream_attempts
            .lock()
            .unwrap()
            .push(request.model.clone());
        if let Some(message) = self.response_stream_open_failures.get(&request.model) {
            return Err(ProviderError::new(
                ProviderErrorKind::ProviderUnavailable,
                ProviderId::OpenAi,
                Some(503),
                *message,
            ));
        }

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

fn test_provider_snapshot() -> ProviderSnapshot {
    provider_snapshot(TestProvider::default())
}

fn provider_snapshot(provider: TestProvider) -> ProviderSnapshot {
    ProviderSnapshot::from([(
        PROVIDER_CONNECTION_ID,
        Arc::new(provider) as Arc<dyn Provider>,
    )])
}

fn default_permissions() -> ModelPermissionSnapshot {
    ModelPermissionSnapshot::new([
        (
            (TEST_CLIENT_ID, GENERATION_MODEL_ID),
            ModelPermissionEffect::Allow,
        ),
        (
            (TEST_CLIENT_ID, EMBEDDING_MODEL_ID),
            ModelPermissionEffect::Allow,
        ),
        (
            (TEST_CLIENT_ID, FALLBACK_MODEL_ID),
            ModelPermissionEffect::Allow,
        ),
        (
            (TEST_CLIENT_ID, DECISION_MODEL_ID),
            ModelPermissionEffect::Allow,
        ),
        (
            (TEST_CLIENT_ID, EMBEDDING_FALLBACK_MODEL_ID),
            ModelPermissionEffect::Allow,
        ),
        (
            (TEST_CLIENT_ID, DECISION_FALLBACK_MODEL_ID),
            ModelPermissionEffect::Allow,
        ),
    ])
}

fn test_app_state() -> (AppState, Arc<TestUsageMetrics>) {
    app_state_with(test_provider_snapshot())
}

/// Builds the chat fixture over a caller-supplied provider snapshot.
fn app_state_with(providers: ProviderSnapshot) -> (AppState, Arc<TestUsageMetrics>) {
    build_app_state(
        providers,
        no_rate_limits(),
        default_permissions(),
        PROVIDER_CONNECTION_ID,
    )
}

/// Builds the endpoint fixture with the generation fallback on a chosen provider connection.
fn app_state_with_fallback_provider(
    providers: ProviderSnapshot,
    fallback_provider_id: Uuid,
) -> (AppState, Arc<TestUsageMetrics>) {
    build_app_state(
        providers,
        no_rate_limits(),
        default_permissions(),
        fallback_provider_id,
    )
}

/// Builds the endpoint fixture with caller-controlled model permissions.
fn app_state_with_permissions(
    providers: ProviderSnapshot,
    permissions: ModelPermissionSnapshot,
) -> (AppState, Arc<TestUsageMetrics>) {
    build_app_state(
        providers,
        no_rate_limits(),
        permissions,
        PROVIDER_CONNECTION_ID,
    )
}

/// Builds the endpoint fixture with a caller-controlled rate-limit service.
fn app_state_with_rate_limits(
    providers: ProviderSnapshot,
    rate_limit_service: Arc<dyn RateLimitService>,
) -> (AppState, Arc<TestUsageMetrics>) {
    build_app_state(
        providers,
        rate_limit_service,
        default_permissions(),
        PROVIDER_CONNECTION_ID,
    )
}

fn build_app_state(
    providers: ProviderSnapshot,
    rate_limit_service: Arc<dyn RateLimitService>,
    permissions: ModelPermissionSnapshot,
    fallback_provider_id: Uuid,
) -> (AppState, Arc<TestUsageMetrics>) {
    let metrics = Arc::new(TestUsageMetrics::default());
    let identities = ClientIdentitySnapshot::new([(
        ClientApiKeyHash::from_api_key(TEST_API_KEY),
        ClientAuthenticationRecord {
            id: TEST_CLIENT_ID,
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
                model_id: GENERATION_MODEL_ID,
                provider_id: PROVIDER_CONNECTION_ID,
                provider: ProviderId::OpenAi,
                provider_model: "gpt-4o-mini".to_owned(),
            },
            1_789_156_800,
        ),
        (
            "text-embedding-3-small".to_owned(),
            RouteTarget {
                model_id: EMBEDDING_MODEL_ID,
                provider_id: PROVIDER_CONNECTION_ID,
                provider: ProviderId::OpenAi,
                provider_model: "text-embedding-3-small".to_owned(),
            },
            1_789_156_800,
        ),
        (
            "gpt-6-luna".to_owned(),
            RouteTarget {
                model_id: DECISION_MODEL_ID,
                provider_id: PROVIDER_CONNECTION_ID,
                provider: ProviderId::OpenAi,
                provider_model: "gpt-6-luna".to_owned(),
            },
            1_789_156_800,
        ),
        (
            "gpt-4o".to_owned(),
            RouteTarget {
                model_id: FALLBACK_MODEL_ID,
                provider_id: fallback_provider_id,
                provider: ProviderId::OpenAi,
                provider_model: "gpt-4o".to_owned(),
            },
            1_789_156_800,
        ),
        (
            "text-embedding-3-large".to_owned(),
            RouteTarget {
                model_id: EMBEDDING_FALLBACK_MODEL_ID,
                provider_id: PROVIDER_CONNECTION_ID,
                provider: ProviderId::OpenAi,
                provider_model: "text-embedding-3-large".to_owned(),
            },
            1_789_156_800,
        ),
        (
            "gpt-6-luna-fallback".to_owned(),
            RouteTarget {
                model_id: DECISION_FALLBACK_MODEL_ID,
                provider_id: PROVIDER_CONNECTION_ID,
                provider: ProviderId::OpenAi,
                provider_model: "gpt-6-luna-fallback".to_owned(),
            },
            1_789_156_800,
        ),
    ]);
    let model_routes = ModelRoutingSnapshot::new([
        ("generation-default".to_owned(), GENERATION_MODEL_ID),
        ("embed-default".to_owned(), EMBEDDING_MODEL_ID),
        ("decision-default".to_owned(), DECISION_MODEL_ID),
        ("generation-fallback".to_owned(), FALLBACK_MODEL_ID),
        ("embed-fallback".to_owned(), EMBEDDING_FALLBACK_MODEL_ID),
        ("decision-fallback".to_owned(), DECISION_FALLBACK_MODEL_ID),
    ]);
    let policy_service = ModelRoutingPolicyService::with_permissions(
        Arc::new(InMemoryModelRoutingProvider::new(model_routes)),
        Arc::new(InMemoryModelCatalogProvider::new(known_models)),
        Arc::new(InMemoryModelPermissionProvider::new(permissions)),
    );
    let state = AppState::new(
        Arc::new(ApiKeyAuthenticationService::new(identity_provider)),
        Arc::new(policy_service),
        Arc::new(TestUsageLimitService {
            metrics: Arc::clone(&metrics),
        }),
        rate_limit_service,
        Arc::new(InMemoryProviderService::new(providers)),
    );

    (state, metrics)
}

#[tokio::test]
async fn returns_provider_response() {
    let (state, metrics) = test_app_state();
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
    assert_eq!(metrics.tracked_tokens.load(Ordering::SeqCst), 6);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["object"], "chat.completion");
    assert_eq!(body["model"], "gpt-4o-mini");
    assert_eq!(body["choices"][0]["message"]["content"], "hello");
}

#[tokio::test]
async fn returns_decision_response_and_tracks_usage() {
    let (state, metrics) = test_app_state();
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
    assert_eq!(metrics.tracked_tokens.load(Ordering::SeqCst), 5);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["model"], "gpt-6-luna");
    assert_eq!(body["answers"][0]["name"], "damaged");
    assert_eq!(body["answers"][0]["probability"], 0.95);
    assert_eq!(body["usage"]["total_tokens"], 5);
}

#[tokio::test]
async fn returns_decision_provider_error_without_tracking_usage() {
    let providers = ProviderSnapshot::from([(
        PROVIDER_CONNECTION_ID,
        Arc::new(TestProvider {
            fail_decision: true,
            ..Default::default()
        }) as Arc<dyn Provider>,
    )]);
    let (state, metrics) = app_state_with(providers);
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
    assert_eq!(metrics.tracked_tokens.load(Ordering::SeqCst), 0);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["error"]["message"], "invalid decision input");
}

#[tokio::test]
async fn uses_the_next_decision_model_after_a_provider_failure() {
    let attempts = Arc::new(Mutex::new(Vec::new()));
    let provider = TestProvider {
        decision_failures: HashMap::from([("gpt-6-luna".to_owned(), "primary failed")]),
        decision_attempts: Arc::clone(&attempts),
        ..Default::default()
    };
    let (state, metrics) = app_state_with(provider_snapshot(provider));
    let request = Request::post("/v1/decisions")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {TEST_API_KEY}"))
        .body(Body::from(
            json!({
                "model": "decision-default",
                "model_fallbacks": ["decision-fallback"],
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

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        *attempts.lock().unwrap(),
        vec!["gpt-6-luna".to_owned(), "gpt-6-luna-fallback".to_owned()]
    );
    assert_eq!(metrics.validations.load(Ordering::SeqCst), 1);
    assert_eq!(metrics.updates.load(Ordering::SeqCst), 1);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["model"], "gpt-6-luna-fallback");
}

#[tokio::test]
async fn uses_an_allowed_decision_fallback_when_the_primary_model_is_denied() {
    let attempts = Arc::new(Mutex::new(Vec::new()));
    let provider = TestProvider {
        decision_attempts: Arc::clone(&attempts),
        ..Default::default()
    };
    let permissions = ModelPermissionSnapshot::new([
        (
            (TEST_CLIENT_ID, DECISION_MODEL_ID),
            ModelPermissionEffect::Deny,
        ),
        (
            (TEST_CLIENT_ID, DECISION_FALLBACK_MODEL_ID),
            ModelPermissionEffect::Allow,
        ),
    ]);
    let (state, metrics) = app_state_with_permissions(provider_snapshot(provider), permissions);
    let request = Request::post("/v1/decisions")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {TEST_API_KEY}"))
        .body(Body::from(
            json!({
                "model": "decision-default",
                "model_fallbacks": ["decision-fallback"],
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

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        *attempts.lock().unwrap(),
        vec!["gpt-6-luna-fallback".to_owned()]
    );
    assert_eq!(metrics.validations.load(Ordering::SeqCst), 1);
    assert_eq!(metrics.updates.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn uses_the_next_chat_model_after_a_provider_failure() {
    let attempts = Arc::new(Mutex::new(Vec::new()));
    let provider = TestProvider {
        chat_failures: HashMap::from([("gpt-4o-mini".to_owned(), "primary failed")]),
        chat_attempts: Arc::clone(&attempts),
        ..Default::default()
    };
    let (state, metrics) = app_state_with(provider_snapshot(provider));
    let request = Request::post("/v1/chat/completions")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {TEST_API_KEY}"))
        .body(Body::from(
            json!({
                "model": "generation-default",
                "model_fallbacks": ["generation-fallback"],
                "messages": [{"role": "user", "content": "hello"}]
            })
            .to_string(),
        ))
        .unwrap();

    let response = router(state).oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        *attempts.lock().unwrap(),
        vec!["gpt-4o-mini".to_owned(), "gpt-4o".to_owned()]
    );
    assert_eq!(metrics.validations.load(Ordering::SeqCst), 1);
    assert_eq!(metrics.updates.load(Ordering::SeqCst), 1);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["model"], "gpt-4o");
}

#[tokio::test]
async fn uses_an_allowed_fallback_when_the_primary_model_is_denied() {
    let attempts = Arc::new(Mutex::new(Vec::new()));
    let provider = TestProvider {
        chat_attempts: Arc::clone(&attempts),
        ..Default::default()
    };
    let permissions = ModelPermissionSnapshot::new([
        (
            (TEST_CLIENT_ID, GENERATION_MODEL_ID),
            ModelPermissionEffect::Deny,
        ),
        (
            (TEST_CLIENT_ID, FALLBACK_MODEL_ID),
            ModelPermissionEffect::Allow,
        ),
    ]);
    let (state, metrics) = app_state_with_permissions(provider_snapshot(provider), permissions);
    let request = Request::post("/v1/chat/completions")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {TEST_API_KEY}"))
        .body(Body::from(
            json!({
                "model": "generation-default",
                "model_fallbacks": ["generation-fallback"],
                "messages": [{"role": "user", "content": "hello"}]
            })
            .to_string(),
        ))
        .unwrap();

    let response = router(state).oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(*attempts.lock().unwrap(), vec!["gpt-4o".to_owned()]);
    assert_eq!(metrics.validations.load(Ordering::SeqCst), 1);
    assert_eq!(metrics.updates.load(Ordering::SeqCst), 1);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["model"], "gpt-4o");
}

#[tokio::test]
async fn stops_with_forbidden_when_a_reached_fallback_is_denied() {
    let attempts = Arc::new(Mutex::new(Vec::new()));
    let provider = TestProvider {
        chat_failures: HashMap::from([("gpt-4o-mini".to_owned(), "primary failed")]),
        chat_attempts: Arc::clone(&attempts),
        ..Default::default()
    };
    let permissions = ModelPermissionSnapshot::new([
        (
            (TEST_CLIENT_ID, GENERATION_MODEL_ID),
            ModelPermissionEffect::Allow,
        ),
        (
            (TEST_CLIENT_ID, FALLBACK_MODEL_ID),
            ModelPermissionEffect::Deny,
        ),
    ]);
    let (state, _metrics) = app_state_with_permissions(provider_snapshot(provider), permissions);
    let request = Request::post("/v1/chat/completions")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {TEST_API_KEY}"))
        .body(Body::from(
            json!({
                "model": "generation-default",
                "model_fallbacks": ["generation-fallback"],
                "messages": [{"role": "user", "content": "hello"}]
            })
            .to_string(),
        ))
        .unwrap();

    let response = router(state).oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert_eq!(*attempts.lock().unwrap(), vec!["gpt-4o-mini".to_owned()]);
}

#[tokio::test]
async fn returns_only_the_last_provider_error_when_every_chat_model_fails() {
    let attempts = Arc::new(Mutex::new(Vec::new()));
    let provider = TestProvider {
        chat_failures: HashMap::from([
            ("gpt-4o-mini".to_owned(), "primary failed"),
            ("gpt-4o".to_owned(), "fallback failed"),
        ]),
        chat_attempts: Arc::clone(&attempts),
        ..Default::default()
    };
    let (state, _metrics) = app_state_with(provider_snapshot(provider));
    let request = Request::post("/v1/chat/completions")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {TEST_API_KEY}"))
        .body(Body::from(
            json!({
                "model": "generation-default",
                "model_fallbacks": ["generation-fallback"],
                "messages": [{"role": "user", "content": "hello"}]
            })
            .to_string(),
        ))
        .unwrap();

    let response = router(state).oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        *attempts.lock().unwrap(),
        vec!["gpt-4o-mini".to_owned(), "gpt-4o".to_owned()]
    );
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["error"]["message"], "fallback failed");
}

#[tokio::test]
async fn returns_embedding_response_and_tracks_usage() {
    let (state, metrics) = test_app_state();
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
    assert_eq!(metrics.tracked_tokens.load(Ordering::SeqCst), 2);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["object"], "list");
    assert_eq!(body["model"], "text-embedding-3-small");
    assert_eq!(body["data"][0]["embedding"], json!([0.1, -0.2, 0.3]));
    assert_eq!(body["usage"]["total_tokens"], 2);
}

#[tokio::test]
async fn rejects_invalid_embedding_input() {
    let (state, metrics) = test_app_state();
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
    assert_eq!(metrics.tracked_tokens.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn rejects_unknown_embedding_model() {
    let (state, metrics) = test_app_state();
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
    assert_eq!(metrics.tracked_tokens.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn returns_service_unavailable_when_embedding_provider_is_not_configured() {
    let (state, metrics) = app_state_with(ProviderSnapshot::default());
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
    assert_eq!(metrics.tracked_tokens.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn returns_embedding_provider_error() {
    let providers = ProviderSnapshot::from([(
        PROVIDER_CONNECTION_ID,
        Arc::new(TestProvider {
            fail_embedding: true,
            ..Default::default()
        }) as Arc<dyn Provider>,
    )]);
    let (state, metrics) = app_state_with(providers);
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
    assert_eq!(metrics.tracked_tokens.load(Ordering::SeqCst), 0);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["error"]["message"], "invalid embedding input");
}

#[tokio::test]
async fn uses_the_next_embedding_model_after_a_provider_failure() {
    let attempts = Arc::new(Mutex::new(Vec::new()));
    let provider = TestProvider {
        embedding_failures: HashMap::from([(
            "text-embedding-3-small".to_owned(),
            "primary failed",
        )]),
        embedding_attempts: Arc::clone(&attempts),
        ..Default::default()
    };
    let (state, metrics) = app_state_with(provider_snapshot(provider));
    let request = Request::post("/v1/embeddings")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {TEST_API_KEY}"))
        .body(Body::from(
            json!({
                "model": "embed-default",
                "model_fallbacks": ["embed-fallback"],
                "input": "hello"
            })
            .to_string(),
        ))
        .unwrap();

    let response = router(state).oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        *attempts.lock().unwrap(),
        vec![
            "text-embedding-3-small".to_owned(),
            "text-embedding-3-large".to_owned()
        ]
    );
    assert_eq!(metrics.validations.load(Ordering::SeqCst), 1);
    assert_eq!(metrics.updates.load(Ordering::SeqCst), 1);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["model"], "text-embedding-3-large");
}

#[tokio::test]
async fn uses_an_allowed_embedding_fallback_when_the_primary_model_is_denied() {
    let attempts = Arc::new(Mutex::new(Vec::new()));
    let provider = TestProvider {
        embedding_attempts: Arc::clone(&attempts),
        ..Default::default()
    };
    let permissions = ModelPermissionSnapshot::new([
        (
            (TEST_CLIENT_ID, EMBEDDING_MODEL_ID),
            ModelPermissionEffect::Deny,
        ),
        (
            (TEST_CLIENT_ID, EMBEDDING_FALLBACK_MODEL_ID),
            ModelPermissionEffect::Allow,
        ),
    ]);
    let (state, metrics) = app_state_with_permissions(provider_snapshot(provider), permissions);
    let request = Request::post("/v1/embeddings")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {TEST_API_KEY}"))
        .body(Body::from(
            json!({
                "model": "embed-default",
                "model_fallbacks": ["embed-fallback"],
                "input": "hello"
            })
            .to_string(),
        ))
        .unwrap();

    let response = router(state).oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        *attempts.lock().unwrap(),
        vec!["text-embedding-3-large".to_owned()]
    );
    assert_eq!(metrics.validations.load(Ordering::SeqCst), 1);
    assert_eq!(metrics.updates.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn returns_buffered_model_response() {
    let (state, metrics) = test_app_state();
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
    assert_eq!(metrics.tracked_tokens.load(Ordering::SeqCst), 6);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["object"], "response");
    assert_eq!(body["model"], "gpt-4o-mini");
    assert_eq!(body["output"][0]["content"][0]["text"], "hello");
}

#[tokio::test]
async fn uses_a_same_connection_response_fallback_with_previous_response_id() {
    let attempts = Arc::new(Mutex::new(Vec::new()));
    let provider = TestProvider {
        response_failures: HashMap::from([("gpt-4o-mini".to_owned(), "primary failed")]),
        response_attempts: Arc::clone(&attempts),
        ..Default::default()
    };
    let (state, metrics) = app_state_with(provider_snapshot(provider));
    let request = Request::post("/v1/responses")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {TEST_API_KEY}"))
        .body(Body::from(
            json!({
                "model": "generation-default",
                "model_fallbacks": ["generation-fallback"],
                "previous_response_id": "resp-previous",
                "input": "hello"
            })
            .to_string(),
        ))
        .unwrap();

    let response = router(state).oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        *attempts.lock().unwrap(),
        vec!["gpt-4o-mini".to_owned(), "gpt-4o".to_owned()]
    );
    assert_eq!(metrics.validations.load(Ordering::SeqCst), 1);
    assert_eq!(metrics.updates.load(Ordering::SeqCst), 1);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["model"], "gpt-4o");
}

#[tokio::test]
async fn skips_a_cross_connection_response_fallback_with_previous_response_id() {
    let attempts = Arc::new(Mutex::new(Vec::new()));
    let primary = TestProvider {
        response_failures: HashMap::from([("gpt-4o-mini".to_owned(), "primary failed")]),
        response_attempts: Arc::clone(&attempts),
        ..Default::default()
    };
    let fallback = TestProvider {
        response_attempts: Arc::clone(&attempts),
        ..Default::default()
    };
    let providers = ProviderSnapshot::from([
        (
            PROVIDER_CONNECTION_ID,
            Arc::new(primary) as Arc<dyn Provider>,
        ),
        (
            FALLBACK_PROVIDER_CONNECTION_ID,
            Arc::new(fallback) as Arc<dyn Provider>,
        ),
    ]);
    let (state, metrics) =
        app_state_with_fallback_provider(providers, FALLBACK_PROVIDER_CONNECTION_ID);
    let request = Request::post("/v1/responses")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {TEST_API_KEY}"))
        .body(Body::from(
            json!({
                "model": "generation-default",
                "model_fallbacks": ["generation-fallback"],
                "previous_response_id": "resp-previous",
                "input": "hello"
            })
            .to_string(),
        ))
        .unwrap();

    let response = router(state).oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(*attempts.lock().unwrap(), vec!["gpt-4o-mini".to_owned()]);
    assert_eq!(metrics.validations.load(Ordering::SeqCst), 1);
    assert_eq!(metrics.updates.load(Ordering::SeqCst), 0);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["error"]["message"], "primary failed");
}

#[tokio::test]
async fn uses_an_allowed_response_fallback_when_the_primary_model_is_denied() {
    let attempts = Arc::new(Mutex::new(Vec::new()));
    let provider = TestProvider {
        response_attempts: Arc::clone(&attempts),
        ..Default::default()
    };
    let permissions = ModelPermissionSnapshot::new([
        (
            (TEST_CLIENT_ID, GENERATION_MODEL_ID),
            ModelPermissionEffect::Deny,
        ),
        (
            (TEST_CLIENT_ID, FALLBACK_MODEL_ID),
            ModelPermissionEffect::Allow,
        ),
    ]);
    let (state, metrics) = app_state_with_permissions(provider_snapshot(provider), permissions);
    let request = Request::post("/v1/responses")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {TEST_API_KEY}"))
        .body(Body::from(
            json!({
                "model": "generation-default",
                "model_fallbacks": ["generation-fallback"],
                "input": "hello"
            })
            .to_string(),
        ))
        .unwrap();

    let response = router(state).oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(*attempts.lock().unwrap(), vec!["gpt-4o".to_owned()]);
    assert_eq!(metrics.validations.load(Ordering::SeqCst), 1);
    assert_eq!(metrics.updates.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn returns_native_response_stream_as_sse_and_tracks_usage() {
    let (state, metrics) = test_app_state();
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
    assert!(body.contains("\"model\":\"gpt-4o-mini\""));
    assert!(!body.contains("\"model\":\"generation-default\""));
    assert!(!body.contains("[DONE]"));
    assert_eq!(metrics.tracked_tokens.load(Ordering::SeqCst), 6);
}

#[tokio::test]
async fn opens_the_fallback_response_stream_when_the_primary_stream_cannot_open() {
    let attempts = Arc::new(Mutex::new(Vec::new()));
    let provider = TestProvider {
        response_stream_open_failures: HashMap::from([(
            "gpt-4o-mini".to_owned(),
            "primary stream failed",
        )]),
        response_stream_attempts: Arc::clone(&attempts),
        ..Default::default()
    };
    let (state, metrics) = app_state_with(provider_snapshot(provider));
    let request = Request::post("/v1/responses")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {TEST_API_KEY}"))
        .body(Body::from(
            json!({
                "model": "generation-default",
                "model_fallbacks": ["generation-fallback"],
                "input": "hello",
                "stream": true
            })
            .to_string(),
        ))
        .unwrap();

    let response = router(state).oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        *attempts.lock().unwrap(),
        vec!["gpt-4o-mini".to_owned(), "gpt-4o".to_owned()]
    );
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body = String::from_utf8(body.to_vec()).unwrap();
    assert!(body.contains("\"model\":\"gpt-4o\""));
    assert!(!body.contains("\"model\":\"generation-default\""));
    assert_eq!(metrics.validations.load(Ordering::SeqCst), 1);
    assert_eq!(metrics.updates.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn skips_a_cross_connection_response_stream_fallback_with_previous_response_id() {
    let attempts = Arc::new(Mutex::new(Vec::new()));
    let primary = TestProvider {
        response_stream_open_failures: HashMap::from([(
            "gpt-4o-mini".to_owned(),
            "primary stream failed",
        )]),
        response_stream_attempts: Arc::clone(&attempts),
        ..Default::default()
    };
    let fallback = TestProvider {
        response_stream_attempts: Arc::clone(&attempts),
        ..Default::default()
    };
    let providers = ProviderSnapshot::from([
        (
            PROVIDER_CONNECTION_ID,
            Arc::new(primary) as Arc<dyn Provider>,
        ),
        (
            FALLBACK_PROVIDER_CONNECTION_ID,
            Arc::new(fallback) as Arc<dyn Provider>,
        ),
    ]);
    let (state, metrics) =
        app_state_with_fallback_provider(providers, FALLBACK_PROVIDER_CONNECTION_ID);
    let request = Request::post("/v1/responses")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {TEST_API_KEY}"))
        .body(Body::from(
            json!({
                "model": "generation-default",
                "model_fallbacks": ["generation-fallback"],
                "previous_response_id": "resp-previous",
                "input": "hello",
                "stream": true
            })
            .to_string(),
        ))
        .unwrap();

    let response = router(state).oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(*attempts.lock().unwrap(), vec!["gpt-4o-mini".to_owned()]);
    assert_eq!(metrics.validations.load(Ordering::SeqCst), 1);
    assert_eq!(metrics.updates.load(Ordering::SeqCst), 0);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["error"]["message"], "primary stream failed");
}

#[tokio::test]
async fn returns_provider_stream_as_sse_and_tracks_usage() {
    let (state, metrics) = test_app_state();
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
    assert!(body.contains("\"model\":\"gpt-4o-mini\""));
    assert!(!body.contains("\"model\":\"generation-default\""));
    assert_eq!(body.matches("\"total_tokens\":6").count(), 1);
    assert!(body.ends_with("data: [DONE]\n\n"));
    assert_eq!(metrics.tracked_tokens.load(Ordering::SeqCst), 6);
}

#[tokio::test]
async fn opens_the_fallback_chat_stream_when_the_primary_stream_cannot_open() {
    let attempts = Arc::new(Mutex::new(Vec::new()));
    let provider = TestProvider {
        stream_open_failures: HashMap::from([("gpt-4o-mini".to_owned(), "primary stream failed")]),
        stream_attempts: Arc::clone(&attempts),
        ..Default::default()
    };
    let (state, metrics) = app_state_with(provider_snapshot(provider));
    let request = Request::post("/v1/chat/completions")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {TEST_API_KEY}"))
        .body(Body::from(
            json!({
                "model": "generation-default",
                "model_fallbacks": ["generation-fallback"],
                "messages": [{"role": "user", "content": "hello"}],
                "stream": true
            })
            .to_string(),
        ))
        .unwrap();

    let response = router(state).oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        *attempts.lock().unwrap(),
        vec!["gpt-4o-mini".to_owned(), "gpt-4o".to_owned()]
    );
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body = String::from_utf8(body.to_vec()).unwrap();
    assert!(body.contains("\"model\":\"gpt-4o\""));
    assert!(!body.contains("\"model\":\"generation-default\""));
    assert!(body.ends_with("data: [DONE]\n\n"));
    assert_eq!(metrics.validations.load(Ordering::SeqCst), 1);
    assert_eq!(metrics.updates.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn does_not_fallback_after_the_primary_chat_stream_has_opened() {
    let attempts = Arc::new(Mutex::new(Vec::new()));
    let provider = TestProvider {
        stream_body_failure_model: Some("gpt-4o-mini".to_owned()),
        stream_attempts: Arc::clone(&attempts),
        ..Default::default()
    };
    let (state, _metrics) = app_state_with(provider_snapshot(provider));
    let request = Request::post("/v1/chat/completions")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {TEST_API_KEY}"))
        .body(Body::from(
            json!({
                "model": "generation-default",
                "model_fallbacks": ["generation-fallback"],
                "messages": [{"role": "user", "content": "hello"}],
                "stream": true
            })
            .to_string(),
        ))
        .unwrap();

    let response = router(state).oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body = String::from_utf8(body.to_vec()).unwrap();
    assert!(body.contains("stream body failed"));
    assert_eq!(*attempts.lock().unwrap(), vec!["gpt-4o-mini".to_owned()]);
}

/// Verifies that routing to a provider with no adapter reports a gateway failure, not a
/// client error. The catalog is built directly here so the snapshot can name a provider the
/// provider service does not hold.
#[tokio::test]
async fn returns_service_unavailable_when_routed_provider_is_not_configured() {
    let (state, _metrics) = app_state_with(ProviderSnapshot::default());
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
    let (state, metrics) = app_state_with_rate_limits(
        test_provider_snapshot(),
        Arc::new(RejectingRateLimitService(|| RateLimitError::Exceeded {
            retry_after_seconds: 7,
        })),
    );

    let response = router(state).oneshot(chat_request()).await.unwrap();

    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(response.headers()["retry-after"], "7");
    assert_eq!(metrics.tracked_tokens.load(Ordering::SeqCst), 0);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["error"]["type"], "rate_limit_error");
    assert_eq!(body["error"]["code"], "rate_limit_exceeded");
}

/// Verifies that the gateway fails closed when the rate-limit store is unreachable (§3.7).
#[tokio::test]
async fn returns_service_unavailable_when_the_rate_limit_store_is_unreachable() {
    let (state, _metrics) = app_state_with_rate_limits(
        test_provider_snapshot(),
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
    let (state, metrics) = app_state_with_rate_limits(
        test_provider_snapshot(),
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
    assert_eq!(metrics.tracked_tokens.load(Ordering::SeqCst), 0);
}

/// Decisions runs the same rate-limit check as chat: 429 with `Retry-After`, no provider call.
#[tokio::test]
async fn returns_too_many_requests_for_decisions_when_the_rate_limit_is_exceeded() {
    let (state, metrics) = app_state_with_rate_limits(
        test_provider_snapshot(),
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
    assert_eq!(metrics.tracked_tokens.load(Ordering::SeqCst), 0);
}
