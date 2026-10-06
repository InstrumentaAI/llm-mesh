use serde_json::json;

use super::*;

/// Verifies that each upstream status maps to the category the gateway acts on.
#[test]
fn maps_upstream_status_to_an_error_category() {
    let cases = [
        (StatusCode::UNAUTHORIZED, ProviderErrorKind::Authentication),
        (StatusCode::FORBIDDEN, ProviderErrorKind::Authentication),
        (StatusCode::TOO_MANY_REQUESTS, ProviderErrorKind::RateLimit),
        (StatusCode::BAD_REQUEST, ProviderErrorKind::InvalidRequest),
        (StatusCode::NOT_FOUND, ProviderErrorKind::InvalidRequest),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            ProviderErrorKind::InvalidRequest,
        ),
        (
            StatusCode::SERVICE_UNAVAILABLE,
            ProviderErrorKind::Overloaded,
        ),
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            ProviderErrorKind::ProviderUnavailable,
        ),
        (
            StatusCode::BAD_GATEWAY,
            ProviderErrorKind::ProviderUnavailable,
        ),
        (StatusCode::IM_A_TEAPOT, ProviderErrorKind::Unknown),
    ];

    for (status, expected) in cases {
        assert_eq!(OpenAiProvider::error_kind(status), expected, "{status}");
    }
}

/// Verifies that 503 is reported as overload rather than as a generic server failure.
#[test]
fn treats_service_unavailable_as_overload_not_server_error() {
    assert_eq!(
        OpenAiProvider::error_kind(StatusCode::SERVICE_UNAVAILABLE),
        ProviderErrorKind::Overloaded
    );
}

/// Verifies that the upstream message is used when the body carries one.
#[test]
fn reads_the_provider_message_from_the_body() {
    let body = json!({"error": {"message": "you are out of quota"}});

    assert_eq!(
        OpenAiProvider::provider_message(&body),
        "you are out of quota"
    );
}

/// Verifies that a body without a usable message falls back rather than panicking.
#[test]
fn falls_back_when_the_body_carries_no_message() {
    for body in [
        json!({}),
        json!({"error": {}}),
        json!({"error": {"message": 7}}),
    ] {
        assert_eq!(
            OpenAiProvider::provider_message(&body),
            "OpenAI returned an unsuccessful response"
        );
    }
}

/// Verifies that a deployment identifier selects the Azure-style endpoint path.
#[test]
fn builds_the_endpoint_for_each_deployment_style() {
    let base = OpenAiProviderConfiguration {
        base_url: "https://example.test/v1/".to_owned(),
        api_version: None,
        api_key: "key".to_owned(),
        deployment_id: None,
        timeout: Duration::from_secs(1),
    };

    let direct = OpenAiProvider::new(base.clone());
    assert_eq!(
        direct.endpoint(),
        "https://example.test/v1/chat/completions"
    );

    let deployed = OpenAiProvider::new(OpenAiProviderConfiguration {
        deployment_id: Some("gpt4o".to_owned()),
        ..base
    });
    assert_eq!(
        deployed.endpoint(),
        "https://example.test/v1/openai/deployments/gpt4o/chat/completions"
    );
}
