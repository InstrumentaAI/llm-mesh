use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;

use crate::{
    providers::{ProviderError, ProviderErrorKind, ProviderId},
    services::{AuthenticationError, PolicyError, UsageError},
};

/// Errors surfaced by the V1 chat-completions endpoint.
pub enum ChatCompletionApiError {
    InvalidJson(String),
    InvalidRequest(String),
    Authentication(AuthenticationError),
    Policy(PolicyError),
    Provider(ProviderError),
    /// Routing chose a provider the gateway supports, but this deployment has not set it up
    /// (for example, its API key is missing), so no request was sent.
    ProviderNotConfigured(ProviderId),
    Usage(UsageError),
}

#[derive(Serialize)]
struct ErrorResponse {
    error: ErrorDetail,
}

#[derive(Serialize)]
struct ErrorDetail {
    message: String,
    #[serde(rename = "type")]
    kind: &'static str,
    param: Option<String>,
    code: Option<String>,
}

impl ChatCompletionApiError {
    fn response_parts(self) -> (StatusCode, ErrorDetail) {
        match self {
            Self::InvalidJson(message) | Self::InvalidRequest(message) => (
                StatusCode::BAD_REQUEST,
                ErrorDetail {
                    message,
                    kind: "invalid_request_error",
                    param: None,
                    code: None,
                },
            ),
            Self::Authentication(error) => (
                StatusCode::UNAUTHORIZED,
                ErrorDetail {
                    message: error.to_string(),
                    kind: "authentication_error",
                    param: None,
                    code: None,
                },
            ),
            Self::Policy(error) => (
                StatusCode::BAD_REQUEST,
                ErrorDetail {
                    message: error.to_string(),
                    kind: "invalid_request_error",
                    param: Some("model".to_owned()),
                    code: None,
                },
            ),
            Self::ProviderNotConfigured(provider) => (
                StatusCode::SERVICE_UNAVAILABLE,
                ErrorDetail {
                    message: format!("provider '{provider}' is not configured"),
                    kind: "provider_error",
                    param: None,
                    code: None,
                },
            ),
            Self::Usage(error @ UsageError::QuotaExceeded { .. }) => (
                StatusCode::TOO_MANY_REQUESTS,
                ErrorDetail {
                    message: error.to_string(),
                    kind: "rate_limit_error",
                    param: None,
                    code: Some("quota_exceeded".to_owned()),
                },
            ),
            Self::Usage(error @ UsageError::Unavailable(_)) => (
                StatusCode::SERVICE_UNAVAILABLE,
                ErrorDetail {
                    message: error.to_string(),
                    kind: "usage_error",
                    param: None,
                    code: Some("usage_store_unavailable".to_owned()),
                },
            ),
            Self::Usage(error) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                ErrorDetail {
                    message: error.to_string(),
                    kind: "usage_error",
                    param: None,
                    code: None,
                },
            ),
            Self::Provider(error) => {
                let (status, kind) = match error.kind {
                    ProviderErrorKind::Authentication => {
                        (StatusCode::BAD_GATEWAY, "provider_authentication_error")
                    }
                    ProviderErrorKind::InvalidRequest => {
                        (StatusCode::BAD_REQUEST, "invalid_request_error")
                    }
                    ProviderErrorKind::RateLimit => {
                        (StatusCode::TOO_MANY_REQUESTS, "rate_limit_error")
                    }
                    ProviderErrorKind::Overloaded | ProviderErrorKind::ProviderUnavailable => {
                        (StatusCode::SERVICE_UNAVAILABLE, "provider_error")
                    }
                    ProviderErrorKind::Timeout => {
                        (StatusCode::GATEWAY_TIMEOUT, "provider_timeout_error")
                    }
                    ProviderErrorKind::Unknown => (StatusCode::BAD_GATEWAY, "provider_error"),
                };

                (
                    status,
                    ErrorDetail {
                        message: error.message,
                        kind,
                        param: None,
                        code: error.status.map(|status| status.to_string()),
                    },
                )
            }
        }
    }
}

impl IntoResponse for ChatCompletionApiError {
    fn into_response(self) -> Response {
        let (status, error) = self.response_parts();
        (status, Json(ErrorResponse { error })).into_response()
    }
}

impl From<AuthenticationError> for ChatCompletionApiError {
    fn from(error: AuthenticationError) -> Self {
        Self::Authentication(error)
    }
}

impl From<PolicyError> for ChatCompletionApiError {
    fn from(error: PolicyError) -> Self {
        Self::Policy(error)
    }
}

impl From<ProviderError> for ChatCompletionApiError {
    fn from(error: ProviderError) -> Self {
        Self::Provider(error)
    }
}

impl From<UsageError> for ChatCompletionApiError {
    fn from(error: UsageError) -> Self {
        Self::Usage(error)
    }
}
