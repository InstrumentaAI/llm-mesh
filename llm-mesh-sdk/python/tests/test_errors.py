import pickle

import httpx
import pytest

from llm_mesh import LLMMesh, LLMMeshError, QuotaExceeded, RateLimited

MESSAGES = [{"role": "user", "content": "Hello"}]


def gateway_error(type_: str, code: str | None, message: str, param=None):
    return {"error": {"message": message, "type": type_, "param": param, "code": code}}


def call_with(response: httpx.Response):
    client = LLMMesh(
        api_key="client-key",
        base_url="http://gateway:8080",
        http_client=httpx.Client(transport=httpx.MockTransport(lambda _: response)),
    )
    client.chat_completion(model="generation-default", messages=MESSAGES)


def test_rate_limit_rejection_raises_rate_limited_with_retry_after():
    response = httpx.Response(
        429,
        headers={"Retry-After": "7"},
        json=gateway_error("rate_limit_error", "rate_limit_exceeded", "rate limit exceeded"),
    )

    with pytest.raises(RateLimited) as caught:
        call_with(response)

    assert caught.value.status_code == 429
    assert caught.value.code == "rate_limit_exceeded"
    assert caught.value.retry_after == 7


def test_rate_limited_without_retry_after_header_has_no_retry_after():
    response = httpx.Response(
        429, json=gateway_error("rate_limit_error", "rate_limit_exceeded", "limited")
    )

    with pytest.raises(RateLimited) as caught:
        call_with(response)

    assert caught.value.retry_after is None


def test_exhausted_token_budget_raises_quota_exceeded():
    response = httpx.Response(
        429, json=gateway_error("rate_limit_error", "quota_exceeded", "quota exceeded")
    )

    with pytest.raises(QuotaExceeded) as caught:
        call_with(response)

    assert not isinstance(caught.value, RateLimited)
    assert caught.value.message == "quota exceeded"


def test_upstream_provider_rate_limit_is_a_plain_gateway_error():
    # The provider's own 429 passes through with its status as the code, not a gateway limit.
    response = httpx.Response(
        429, json=gateway_error("rate_limit_error", "429", "openai provider request failed")
    )

    with pytest.raises(LLMMeshError) as caught:
        call_with(response)

    assert type(caught.value) is LLMMeshError
    assert caught.value.type == "rate_limit_error"


def test_other_gateway_errors_carry_the_error_body_fields():
    response = httpx.Response(
        403,
        json=gateway_error(
            "permission_error", "model_access_denied", "access denied", param="model"
        ),
    )

    with pytest.raises(LLMMeshError) as caught:
        call_with(response)

    error = caught.value
    assert (error.status_code, error.type, error.code, error.param, error.message) == (
        403,
        "permission_error",
        "model_access_denied",
        "model",
        "access denied",
    )


def test_non_json_error_body_still_raises_a_gateway_error():
    response = httpx.Response(502, text="<html>Bad Gateway</html>")

    with pytest.raises(LLMMeshError) as caught:
        call_with(response)

    assert caught.value.status_code == 502
    assert caught.value.code is None
    assert "502" in str(caught.value)


def test_redirect_is_raised_as_a_gateway_error():
    response = httpx.Response(302, headers={"Location": "https://gateway:8443/v1/chat/completions"})

    with pytest.raises(LLMMeshError) as caught:
        call_with(response)

    assert caught.value.status_code == 302


def test_successful_status_with_a_non_json_body_raises_a_gateway_error():
    response = httpx.Response(200, text="<html>Proxy login</html>")

    with pytest.raises(LLMMeshError) as caught:
        call_with(response)

    assert caught.value.status_code == 200


def test_error_with_an_empty_message_and_no_reason_phrase_still_has_a_message():
    # HTTP/2 responses carry no reason phrase.
    response = httpx.Response(
        502,
        json=gateway_error("provider_error", None, ""),
        extensions={"reason_phrase": b""},
    )

    with pytest.raises(LLMMeshError) as caught:
        call_with(response)

    assert caught.value.message


@pytest.mark.parametrize(
    "error",
    [
        LLMMeshError("denied", status_code=403, type="permission_error", code="x", param="model"),
        RateLimited("limited", retry_after=7, status_code=429, code="rate_limit_exceeded"),
        QuotaExceeded("quota", status_code=429, code="quota_exceeded"),
    ],
)
def test_errors_survive_pickling(error):
    # Errors raised in a worker process are pickled to reach the parent process.
    restored = pickle.loads(pickle.dumps(error))

    assert type(restored) is type(error)
    assert vars(restored) == vars(error)
    assert str(restored) == str(error)
