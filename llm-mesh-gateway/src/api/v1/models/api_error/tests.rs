use super::*;

#[test]
fn maps_unimplemented_rate_limiting_to_not_implemented() {
    let (status, error) =
        ApiError::from(RequestLimitError::RateLimitingNotImplemented).response_parts();

    assert_eq!(status, StatusCode::NOT_IMPLEMENTED);
    assert_eq!(error.kind, "not_implemented_error");
    assert_eq!(error.code.as_deref(), Some("rate_limiting_not_implemented"));
}
