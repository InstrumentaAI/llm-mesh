use std::{env, sync::Arc, time::Duration};

use async_trait::async_trait;
use reqwest::{Client, StatusCode};
use serde_json::Value;

use super::{
    Provider, ProviderChatCompletionRequest, ProviderChatCompletionResponse, ProviderError,
    ProviderErrorKind, ProviderName,
};

const DEFAULT_OPENAI_BASE_URL: &str = "https://api.openai.com/v1";
const DEFAULT_OPENAI_TIMEOUT_SECONDS: u64 = 60;

/// A model entry available through an OpenAI-compatible provider.
#[derive(Clone, Debug)]
pub struct ModelConfiguration {
    pub name: String,
}

/// Gateway-controlled settings for the OpenAI provider.
#[derive(Clone)]
pub struct OpenAiProviderConfiguration {
    pub base_url: String,
    pub api_version: Option<String>,
    pub api_key: String,
    pub deployment_id: Option<String>,
    pub model_list: Option<Vec<ModelConfiguration>>,
    pub timeout: Duration,
}

impl OpenAiProviderConfiguration {
    /// Loads the initial OpenAI configuration from the process environment.
    pub fn from_env() -> Self {
        Self {
            base_url: env::var("OPENAI_BASE_URL")
                .unwrap_or_else(|_| DEFAULT_OPENAI_BASE_URL.to_owned()),
            api_version: env::var("OPENAI_API_VERSION").ok(),
            api_key: env::var("OPENAI_API_KEY").unwrap_or_default(),
            deployment_id: env::var("OPENAI_DEPLOYMENT_ID").ok(),
            model_list: None,
            timeout: Duration::from_secs(DEFAULT_OPENAI_TIMEOUT_SECONDS),
        }
    }
}

/// Native HTTP implementation of the OpenAI provider.
pub struct OpenAiProvider {
    client: Client,
    configuration: OpenAiProviderConfiguration,
}

impl OpenAiProvider {
    pub fn new(configuration: OpenAiProviderConfiguration) -> Self {
        Self {
            client: Client::new(),
            configuration,
        }
    }

    fn error_kind(status: StatusCode) -> ProviderErrorKind {
        match status {
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => ProviderErrorKind::Authentication,
            StatusCode::TOO_MANY_REQUESTS => ProviderErrorKind::RateLimit,
            StatusCode::BAD_REQUEST | StatusCode::NOT_FOUND | StatusCode::UNPROCESSABLE_ENTITY => {
                ProviderErrorKind::InvalidRequest
            }
            StatusCode::SERVICE_UNAVAILABLE => ProviderErrorKind::Overloaded,
            status if status.is_server_error() => ProviderErrorKind::ProviderUnavailable,
            _ => ProviderErrorKind::Unknown,
        }
    }

    fn provider_message(body: &Value) -> String {
        body.pointer("/error/message")
            .and_then(Value::as_str)
            .unwrap_or("OpenAI returned an unsuccessful response")
            .to_owned()
    }

    fn endpoint(&self) -> String {
        match &self.configuration.deployment_id {
            Some(deployment_id) => format!(
                "{}/openai/deployments/{deployment_id}/chat/completions",
                self.configuration.base_url.trim_end_matches('/')
            ),
            None => format!(
                "{}/chat/completions",
                self.configuration.base_url.trim_end_matches('/')
            ),
        }
    }

    fn supports_model(&self, model: &str) -> bool {
        self.configuration
            .model_list
            .as_ref()
            .is_none_or(|models| models.iter().any(|configured| configured.name == model))
    }
}

#[async_trait]
impl Provider for OpenAiProvider {
    fn name(&self) -> ProviderName {
        ProviderName::OpenAi
    }

    async fn chat_completion(
        &self,
        request: ProviderChatCompletionRequest,
    ) -> Result<ProviderChatCompletionResponse, ProviderError> {
        if self.configuration.api_key.trim().is_empty() {
            return Err(ProviderError::new(
                ProviderErrorKind::Authentication,
                self.name().as_str(),
                None,
                "OpenAI API key is not configured",
            ));
        }
        if !self.supports_model(&request.model) {
            return Err(ProviderError::new(
                ProviderErrorKind::InvalidRequest,
                self.name().as_str(),
                None,
                format!("model '{}' is not configured", request.model),
            ));
        }

        let timeout = request
            .timeout
            .as_ref()
            .map_or(self.configuration.timeout, |timeout| timeout.duration());
        let mut request_builder = self
            .client
            .post(self.endpoint())
            .bearer_auth(&self.configuration.api_key)
            .timeout(timeout)
            .json(&request);
        if let Some(api_version) = &self.configuration.api_version {
            request_builder = request_builder.query(&[("api-version", api_version)]);
        }
        let response = request_builder.send().await.map_err(|error| {
            let kind = if error.is_timeout() {
                ProviderErrorKind::Timeout
            } else {
                ProviderErrorKind::ProviderUnavailable
            };
            ProviderError::new(kind, self.name().as_str(), None, error.to_string())
        })?;

        let status = response.status();
        if !status.is_success() {
            let body = response.json::<Value>().await.unwrap_or(Value::Null);
            return Err(ProviderError::new(
                Self::error_kind(status),
                self.name().as_str(),
                Some(status.as_u16()),
                Self::provider_message(&body),
            ));
        }

        response.json().await.map_err(|error| {
            ProviderError::new(
                ProviderErrorKind::Unknown,
                self.name().as_str(),
                Some(status.as_u16()),
                format!("failed to decode OpenAI response: {error}"),
            )
        })
    }
}

/// Creates the initially configured OpenAI provider.
pub fn default_provider() -> Arc<dyn Provider> {
    Arc::new(OpenAiProvider::new(OpenAiProviderConfiguration::from_env()))
}
