use axum::{
    Json,
    http::{StatusCode, header::RETRY_AFTER},
    response::{IntoResponse, Response},
};
use serde::Serialize;

use crate::{
    providers::{ProviderError, ProviderErrorKind, ProviderId},
    services::{AuthenticationError, PolicyError, RateLimitError, RequestLimitError},
};

/// Errors shared by the V1 generation endpoints.
pub enum ApiError {
    InvalidJson(String),
    InvalidRequest(String),
    Authentication(AuthenticationError),
    Policy(PolicyError),
    Provider(ProviderError),
    /// Routing chose a provider the gateway supports, but this deployment has not set it up
    /// (for example, its API key is missing), so no request was sent.
    ProviderNotConfigured(ProviderId),
    RequestLimit(RequestLimitError),
    RateLimit(RateLimitError),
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

impl ApiError {
    /// Converts a gateway failure into its HTTP status and OpenAI-compatible error body.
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
            Self::Policy(PolicyError::ModelAccessDenied) => (
                StatusCode::FORBIDDEN,
                ErrorDetail {
                    message: PolicyError::ModelAccessDenied.to_string(),
                    kind: "permission_error",
                    param: Some("model".to_owned()),
                    code: Some("model_access_denied".to_owned()),
                },
            ),
            Self::Policy(error @ PolicyError::Rejected(_)) => (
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
            Self::RequestLimit(error @ RequestLimitError::QuotaExceeded { .. }) => (
                StatusCode::TOO_MANY_REQUESTS,
                ErrorDetail {
                    message: error.to_string(),
                    kind: "rate_limit_error",
                    param: None,
                    code: Some("quota_exceeded".to_owned()),
                },
            ),
            Self::RequestLimit(error @ RequestLimitError::Unavailable(_)) => (
                StatusCode::SERVICE_UNAVAILABLE,
                ErrorDetail {
                    message: error.to_string(),
                    kind: "usage_error",
                    param: None,
                    code: Some("usage_store_unavailable".to_owned()),
                },
            ),
            Self::RequestLimit(error) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                ErrorDetail {
                    message: error.to_string(),
                    kind: "usage_error",
                    param: None,
                    code: None,
                },
            ),
            Self::RateLimit(error @ RateLimitError::Exceeded { .. }) => (
                StatusCode::TOO_MANY_REQUESTS,
                ErrorDetail {
                    message: error.to_string(),
                    kind: "rate_limit_error",
                    param: None,
                    code: Some("rate_limit_exceeded".to_owned()),
                },
            ),
            Self::RateLimit(error @ RateLimitError::Unavailable(_)) => (
                StatusCode::SERVICE_UNAVAILABLE,
                ErrorDetail {
                    message: error.to_string(),
                    kind: "rate_limit_error",
                    param: None,
                    code: Some("rate_limit_store_unavailable".to_owned()),
                },
            ),
            Self::RateLimit(error) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                ErrorDetail {
                    message: error.to_string(),
                    kind: "rate_limit_error",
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

impl IntoResponse for ApiError {
    /// Serializes the error using the shared V1 error envelope.
    fn into_response(self) -> Response {
        // §3.6 of the rate-limiting RFC: tell the caller when the rejecting window ends.
        let retry_after = match &self {
            Self::RateLimit(RateLimitError::Exceeded {
                retry_after_seconds,
            }) => Some(*retry_after_seconds),
            _ => None,
        };

        let (status, error) = self.response_parts();
        let mut response = (status, Json(ErrorResponse { error })).into_response();
        if let Some(seconds) = retry_after {
            response.headers_mut().insert(RETRY_AFTER, seconds.into());
        }
        response
    }
}

impl From<AuthenticationError> for ApiError {
    /// Wraps an authentication failure for endpoint propagation.
    fn from(error: AuthenticationError) -> Self {
        Self::Authentication(error)
    }
}

impl From<PolicyError> for ApiError {
    /// Wraps a policy failure for endpoint propagation.
    fn from(error: PolicyError) -> Self {
        Self::Policy(error)
    }
}

impl From<ProviderError> for ApiError {
    /// Wraps a provider failure for endpoint propagation.
    fn from(error: ProviderError) -> Self {
        Self::Provider(error)
    }
}

impl From<RequestLimitError> for ApiError {
    /// Wraps a request-limit failure for endpoint propagation.
    fn from(error: RequestLimitError) -> Self {
        Self::RequestLimit(error)
    }
}

impl From<RateLimitError> for ApiError {
    /// Wraps a rate-limit failure for endpoint propagation.
    fn from(error: RateLimitError) -> Self {
        Self::RateLimit(error)
    }
}
