use serde::{Deserialize, Serialize};

/// OpenAI-compatible description of one available model.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ModelObject {
    pub id: String,
    pub object: String,
    pub created: i64,
    pub owned_by: String,
    pub shutdown_date: Option<String>,
}

/// OpenAI-compatible response returned by `GET /v1/models`.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ModelListResponse {
    pub object: String,
    pub data: Vec<ModelObject>,
}

#[cfg(test)]
mod tests;
