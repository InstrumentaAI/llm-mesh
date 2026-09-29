use axum::http::HeaderValue;

use super::*;

fn headers(values: impl IntoIterator<Item = &'static str>) -> HeaderMap {
    let mut headers = HeaderMap::new();
    for value in values {
        headers.append(AUTHORIZATION, HeaderValue::from_static(value));
    }
    headers
}

/// Verifies that a well-formed bearer credential is returned without its scheme.
#[test]
fn accepts_a_single_bearer_token() {
    assert_eq!(bearer_token(&headers(["Bearer abc123"])).unwrap(), "abc123");
}

/// Verifies that the scheme is matched without regard to case, as HTTP requires.
#[test]
fn accepts_any_case_of_the_bearer_scheme() {
    for value in ["bearer abc123", "BEARER abc123", "BeArEr abc123"] {
        assert_eq!(
            bearer_token(&headers([value])).unwrap(),
            "abc123",
            "{value}"
        );
    }
}

/// Verifies that every malformed credential is refused the same way, revealing nothing
/// about which part was wrong.
#[test]
fn rejects_malformed_credentials() {
    let cases = [
        ("no header", vec![]),
        ("empty value", vec![""]),
        ("scheme only", vec!["Bearer"]),
        ("scheme and space", vec!["Bearer "]),
        ("wrong scheme", vec!["Basic abc123"]),
        ("no scheme", vec!["abc123"]),
        ("extra parts", vec!["Bearer abc123 extra"]),
        ("two headers", vec!["Bearer abc123", "Bearer def456"]),
    ];

    for (label, values) in cases {
        assert!(
            matches!(
                bearer_token(&headers(values)),
                Err(AuthenticationError::InvalidCredentials)
            ),
            "{label}"
        );
    }
}

/// Verifies that a header carrying non-text bytes is refused rather than panicking.
#[test]
fn rejects_a_header_that_is_not_text() {
    let mut map = HeaderMap::new();
    map.insert(
        AUTHORIZATION,
        HeaderValue::from_bytes(b"Bearer \xff\xfe").expect("bytes form a valid header value"),
    );

    assert!(matches!(
        bearer_token(&map),
        Err(AuthenticationError::InvalidCredentials)
    ));
}
