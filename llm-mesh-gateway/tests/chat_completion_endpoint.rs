use async_trait::async_trait;
use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use llm_mesh_gateway::{
    api::v1::models::{ChatCompletionRequest, ChatCompletionResponse},
    app_state::AppState,
    providers::{Provider, ProviderError, ProviderName},
    routes::router,
    services::{UsageError, UsageService, default_authentication_service, default_policy_service},
};
use serde_json::json;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use tower::ServiceExt;

struct TestUsageService {
    tracked: Arc<AtomicBool>,
}

#[async_trait]
impl UsageService for TestUsageService {
    async fn track_chat_completion(
        &self,
        _request: &ChatCompletionRequest,
        _response: &ChatCompletionResponse,
    ) -> Result<(), UsageError> {
        self.tracked.store(true, Ordering::SeqCst);
        Ok(())
    }
}

struct TestProvider;

#[async_trait]
impl Provider for TestProvider {
    fn name(&self) -> ProviderName {
        ProviderName::OpenAi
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
}

fn test_app_state() -> (AppState, Arc<AtomicBool>) {
    let tracked = Arc::new(AtomicBool::new(false));
    let state = AppState::new(
        default_authentication_service(),
        default_policy_service(),
        Arc::new(TestUsageService {
            tracked: Arc::clone(&tracked),
        }),
        Arc::new(TestProvider),
    );

    (state, tracked)
}

#[tokio::test]
async fn returns_provider_response() {
    let (state, usage_tracked) = test_app_state();
    let request = Request::post("/v1/chat/completions")
        .header("content-type", "application/json")
        .body(Body::from(
            json!({
                "model": "gpt-4o-mini",
                "messages": [{"role": "user", "content": "hello"}]
            })
            .to_string(),
        ))
        .unwrap();
    let response = router(state).oneshot(request).await.unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert!(usage_tracked.load(Ordering::SeqCst));
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["object"], "chat.completion");
    assert_eq!(body["model"], "gpt-4o-mini");
    assert_eq!(body["choices"][0]["message"]["content"], "hello");
}
