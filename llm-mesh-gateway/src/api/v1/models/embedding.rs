use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::Timeout;

/// Input accepted by the OpenAI-compatible Embeddings API.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(untagged)]
pub enum EmbeddingInput {
    Text(String),
    Texts(Vec<String>),
    Tokens(Vec<u32>),
    TokenBatches(Vec<Vec<u32>>),
}

impl EmbeddingInput {
    /// Returns whether the request contains no usable text or tokens.
    fn is_empty(&self) -> bool {
        match self {
            Self::Text(text) => text.trim().is_empty(),
            Self::Texts(texts) => {
                texts.is_empty() || texts.iter().any(|text| text.trim().is_empty())
            }
            Self::Tokens(tokens) => tokens.is_empty(),
            Self::TokenBatches(batches) => batches.is_empty() || batches.iter().any(Vec::is_empty),
        }
    }
}

/// Output encoding requested for embedding vectors.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum EmbeddingEncodingFormat {
    Float,
    Base64,
}

/// V1 OpenAI-compatible embeddings request.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct EmbeddingRequest {
    pub model: String,
    pub input: EmbeddingInput,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dimensions: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub encoding_format: Option<EmbeddingEncodingFormat>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    #[serde(skip_serializing)]
    pub timeout: Option<Timeout>,
    #[serde(default, skip_serializing)]
    pub model_fallbacks: Vec<String>,
    /// Additional OpenAI-compatible parameters that are not modeled explicitly.
    #[serde(flatten)]
    pub extra: HashMap<String, Value>,
}

impl EmbeddingRequest {
    /// Validates the gateway-owned part of the Embeddings API contract.
    pub fn validate(&self) -> Result<(), String> {
        if self.model.trim().is_empty() {
            return Err("model must not be empty".to_owned());
        }
        if self.input.is_empty() {
            return Err("input must not be empty".to_owned());
        }
        if self.dimensions == Some(0) {
            return Err("dimensions must be greater than zero".to_owned());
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

/// Vector returned by an embeddings provider in the requested encoding.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(untagged)]
pub enum EmbeddingVector {
    Float(Vec<f64>),
    Base64(String),
}

/// One vector in an OpenAI-compatible embeddings response.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct EmbeddingData {
    pub object: String,
    pub embedding: EmbeddingVector,
    pub index: u32,
    #[serde(flatten)]
    pub extra: HashMap<String, Value>,
}

/// Token usage reported for an embeddings request.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct EmbeddingUsage {
    pub prompt_tokens: u64,
    pub total_tokens: u64,
    #[serde(flatten)]
    pub extra: HashMap<String, Value>,
}

/// V1 OpenAI-compatible embeddings response.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct EmbeddingResponse {
    pub object: String,
    pub data: Vec<EmbeddingData>,
    pub model: String,
    pub usage: EmbeddingUsage,
    #[serde(flatten)]
    pub extra: HashMap<String, Value>,
}

impl EmbeddingResponse {
    /// Returns the provider-reported token usage used for quota accounting.
    pub fn total_tokens(&self) -> u64 {
        self.usage.total_tokens
    }
}

#[cfg(test)]
mod tests;
