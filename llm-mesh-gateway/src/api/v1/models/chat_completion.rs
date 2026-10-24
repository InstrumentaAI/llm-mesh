use std::{
    collections::{HashMap, HashSet},
    time::Duration,
};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// V1 OpenAI-compatible chat-completion request.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ChatCompletionRequest {
    pub model: String,
    #[serde(default)]
    pub messages: Vec<Value>,
    #[serde(skip_serializing)]
    pub timeout: Option<Timeout>,
    /// Alias or raw model names tried, in order, if the primary target fails.
    ///
    /// Optional: `#[serde(default)]` means a request that omits this field
    /// entirely deserializes fine and gets an empty list, not an error.
    #[serde(default, skip_serializing)]
    pub model_fallbacks: Vec<String>,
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
        if self
            .stream_options
            .as_ref()
            .is_some_and(|options| !options.is_object())
        {
            return Err("stream_options must be an object".to_owned());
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
        self.validate_model_fallbacks()?;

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

    /// Rejects an empty or duplicate `model_fallbacks` entry.
    ///
    /// An empty list is valid: a caller that doesn't know `model_fallbacks`
    /// is optional and sends `[]` anyway is treated the same as one that
    /// omits the field entirely.
    fn validate_model_fallbacks(&self) -> Result<(), String> {
        if self
            .model_fallbacks
            .iter()
            .any(|name| name.trim().is_empty())
        {
            return Err("model_fallbacks entries must not be empty".to_owned());
        }

        let mut seen = HashSet::with_capacity(self.model_fallbacks.len());
        if let Some(duplicate) = self
            .model_fallbacks
            .iter()
            .find(|name| !seen.insert(name.as_str()))
        {
            return Err(format!(
                "model_fallbacks contains a duplicate: '{duplicate}'"
            ));
        }

        Ok(())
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
    pub(super) fn is_valid(&self) -> bool {
        match self {
            Self::Integer(seconds) => *seconds > 0,
            Self::Float(seconds) => seconds.is_finite() && *seconds > 0.0,
        }
    }

    /// Converts the request value into an HTTP client timeout.
    pub fn duration(&self) -> Duration {
        match self {
            Self::Integer(seconds) => Duration::from_secs(*seconds),
            Self::Float(seconds) => Duration::from_secs_f64(*seconds),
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

/// One incremental OpenAI-compatible chat-completion response.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ChatCompletionChunk {
    pub id: String,
    pub object: String,
    pub created: u64,
    pub model: String,
    pub choices: Vec<ChatCompletionChunkChoice>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system_fingerprint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub service_tier: Option<String>,
    #[serde(flatten)]
    pub extra: HashMap<String, Value>,
}

/// One choice update carried by a streaming chat-completion chunk.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ChatCompletionChunkChoice {
    pub index: u32,
    pub delta: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finish_reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logprobs: Option<Value>,
    #[serde(flatten)]
    pub extra: HashMap<String, Value>,
}

impl ChatCompletionResponse {
    /// Returns the provider-reported total input and output token usage.
    pub fn total_tokens(&self) -> Option<u64> {
        self.usage.as_ref()?.get("total_tokens")?.as_u64()
    }
}
