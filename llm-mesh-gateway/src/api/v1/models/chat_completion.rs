use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::providers::{
    ProviderChatCompletionRequest, ProviderChatCompletionResponse, ProviderTimeout,
};

/// V1 OpenAI-compatible chat-completion request.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ChatCompletionRequest {
    pub model: String,
    #[serde(default)]
    pub messages: Vec<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timeout: Option<Timeout>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub n: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream_options: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stop: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_completion_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub presence_penalty: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frequency_penalty: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logit_bias: Option<HashMap<String, i32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub response_format: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seed: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<Value>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_choice: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parallel_tool_calls: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logprobs: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_logprobs: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub safety_identifier: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub functions: Option<Vec<Value>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub function_call: Option<Value>,
    /// Additional OpenAI-compatible parameters that are not modeled explicitly.
    #[serde(flatten)]
    pub extra: HashMap<String, Value>,
}

impl ChatCompletionRequest {
    /// Validates the subset of the V1 chat-completion contract implemented now.
    pub fn validate(&self) -> Result<(), String> {
        if self.model.trim().is_empty() {
            return Err("model must not be empty".to_owned());
        }
        if self.messages.is_empty() {
            return Err("messages must contain at least one message".to_owned());
        }
        if self.stream.unwrap_or(false) {
            return Err("streaming is not supported yet".to_owned());
        }
        if self.max_completion_tokens.is_some() && self.max_tokens.is_some() {
            return Err("max_completion_tokens and max_tokens cannot both be provided".to_owned());
        }
        if self.n == Some(0) {
            return Err("n must be greater than zero".to_owned());
        }
        if self
            .temperature
            .is_some_and(|temperature| !(0.0..=2.0).contains(&temperature))
        {
            return Err("temperature must be between 0 and 2".to_owned());
        }
        if self
            .top_p
            .is_some_and(|top_p| !(0.0..=1.0).contains(&top_p))
        {
            return Err("top_p must be between 0 and 1".to_owned());
        }
        if self
            .presence_penalty
            .is_some_and(|penalty| !(-2.0..=2.0).contains(&penalty))
        {
            return Err("presence_penalty must be between -2 and 2".to_owned());
        }
        if self
            .frequency_penalty
            .is_some_and(|penalty| !(-2.0..=2.0).contains(&penalty))
        {
            return Err("frequency_penalty must be between -2 and 2".to_owned());
        }
        if self
            .timeout
            .as_ref()
            .is_some_and(|timeout| !timeout.is_valid())
        {
            return Err("timeout must be a positive finite number".to_owned());
        }

        for protected in [
            "api_key",
            "api_base",
            "base_url",
            "api_version",
            "deployment_id",
            "model_list",
        ] {
            if self.extra.contains_key(protected) {
                return Err(format!(
                    "{protected} is gateway-managed and cannot be supplied"
                ));
            }
        }

        Ok(())
    }
}

impl From<ChatCompletionRequest> for ProviderChatCompletionRequest {
    fn from(request: ChatCompletionRequest) -> Self {
        Self {
            model: request.model,
            messages: request.messages,
            timeout: request.timeout.map(Into::into),
            temperature: request.temperature,
            top_p: request.top_p,
            n: request.n,
            stream: request.stream,
            stream_options: request.stream_options,
            stop: request.stop,
            max_completion_tokens: request.max_completion_tokens,
            max_tokens: request.max_tokens,
            presence_penalty: request.presence_penalty,
            frequency_penalty: request.frequency_penalty,
            logit_bias: request.logit_bias,
            user: request.user,
            response_format: request.response_format,
            seed: request.seed,
            tools: request.tools,
            tool_choice: request.tool_choice,
            parallel_tool_calls: request.parallel_tool_calls,
            logprobs: request.logprobs,
            top_logprobs: request.top_logprobs,
            safety_identifier: request.safety_identifier,
            functions: request.functions,
            function_call: request.function_call,
            extra: request.extra,
        }
    }
}

/// A request-specific timeout expressed in seconds.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Timeout {
    Integer(u64),
    Float(f64),
}

impl Timeout {
    fn is_valid(&self) -> bool {
        match self {
            Self::Integer(seconds) => *seconds > 0,
            Self::Float(seconds) => seconds.is_finite() && *seconds > 0.0,
        }
    }
}

impl From<Timeout> for ProviderTimeout {
    fn from(timeout: Timeout) -> Self {
        match timeout {
            Timeout::Integer(seconds) => Self::Integer(seconds),
            Timeout::Float(seconds) => Self::Float(seconds),
        }
    }
}

/// V1 OpenAI-compatible chat-completion response.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ChatCompletionResponse {
    pub id: String,
    pub object: String,
    pub created: u64,
    pub model: String,
    pub choices: Vec<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system_fingerprint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub service_tier: Option<String>,
    #[serde(flatten)]
    pub extra: HashMap<String, Value>,
}

impl From<ProviderChatCompletionResponse> for ChatCompletionResponse {
    fn from(response: ProviderChatCompletionResponse) -> Self {
        Self {
            id: response.id,
            object: response.object,
            created: response.created,
            model: response.model,
            choices: response.choices,
            usage: response.usage,
            system_fingerprint: response.system_fingerprint,
            service_tier: response.service_tier,
            extra: response.extra,
        }
    }
}
