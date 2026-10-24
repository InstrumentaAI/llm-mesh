use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::Timeout;

/// V1 OpenAI-compatible Responses API request.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ResponseRequest {
    pub model: String,
    pub input: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instructions: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_output_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub previous_response_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub store: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_choice: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<Value>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub include: Option<Vec<String>>,
    #[serde(skip_serializing)]
    pub timeout: Option<Timeout>,
    #[serde(default, skip_serializing)]
    pub model_fallbacks: Vec<String>,
    /// Additional OpenAI-compatible parameters that are not modeled explicitly.
    #[serde(flatten)]
    pub extra: HashMap<String, Value>,
}

impl ResponseRequest {
    /// Validates the subset of the V1 Responses API contract implemented initially.
    pub fn validate(&self) -> Result<(), String> {
        if self.model.trim().is_empty() {
            return Err("model must not be empty".to_owned());
        }

        match &self.input {
            Value::String(input) if input.trim().is_empty() => {
                return Err("input must not be empty".to_owned());
            }
            Value::Array(input) if input.is_empty() => {
                return Err("input must contain at least one item".to_owned());
            }
            Value::String(_) | Value::Array(_) => {}
            _ => return Err("input must be a string or an array".to_owned()),
        }

        if self.max_output_tokens == Some(0) {
            return Err("max_output_tokens must be greater than zero".to_owned());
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

    /// Rejects empty or duplicate model fallback names.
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

/// V1 OpenAI-compatible Responses API result returned to a gateway client.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ModelResponse {
    pub id: String,
    pub object: String,
    pub created_at: u64,
    pub status: String,
    pub model: String,
    pub output: Vec<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub incomplete_details: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage: Option<Value>,
    #[serde(flatten)]
    pub extra: HashMap<String, Value>,
}

impl ModelResponse {
    /// Returns the provider-reported total input and output token usage.
    pub fn total_tokens(&self) -> Option<u64> {
        self.usage.as_ref()?.get("total_tokens")?.as_u64()
    }
}

#[cfg(test)]
mod tests;
