use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::Timeout;

/// V1 OpenAI-compatible Decisions API request.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct DecisionRequest {
    pub model: String,
    pub input: Value,
    pub questions: Vec<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt_cache_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt_cache_options: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub safety_identifier: Option<String>,
    #[serde(skip_serializing)]
    pub timeout: Option<Timeout>,
    #[serde(default, skip_serializing)]
    pub model_fallbacks: Vec<String>,
    /// Additional OpenAI-compatible parameters that are not modeled explicitly.
    #[serde(flatten)]
    pub extra: HashMap<String, Value>,
}

impl DecisionRequest {
    /// Validates the gateway-owned part of the Decisions API contract.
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

        if self.questions.is_empty() || self.questions.len() > 400 {
            return Err("questions must contain between 1 and 400 items".to_owned());
        }
        if self.questions.iter().any(|question| !question.is_object()) {
            return Err("each question must be an object".to_owned());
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

/// Provider-reported token usage for a Decisions API request.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct DecisionUsage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub total_tokens: u64,
    #[serde(flatten)]
    pub extra: HashMap<String, Value>,
}

/// V1 OpenAI-compatible Decisions API result returned to a gateway client.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct DecisionResponse {
    pub model: String,
    pub answers: Vec<Value>,
    pub usage: DecisionUsage,
    #[serde(flatten)]
    pub extra: HashMap<String, Value>,
}

impl DecisionResponse {
    /// Returns the provider-reported token usage used for quota accounting.
    pub fn total_tokens(&self) -> u64 {
        self.usage.total_tokens
    }
}

#[cfg(test)]
mod tests;
