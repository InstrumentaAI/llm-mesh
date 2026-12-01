import json

import httpx
import pytest

from llm_mesh import LLMMesh

MESSAGES = [{"role": "user", "content": "Hello"}]
COMPLETION = {
    "id": "chatcmpl-1",
    "object": "chat.completion",
    "model": "gpt-4o-mini",
    "choices": [{"index": 0, "message": {"role": "assistant", "content": "Hi"}}],
}


class RecordingTransport(httpx.MockTransport):
    """Answers every request with one fixed response and keeps the requests it received."""

    def __init__(self, response: httpx.Response):
        self.requests: list[httpx.Request] = []

        def handler(request: httpx.Request) -> httpx.Response:
            self.requests.append(request)
            return response

        super().__init__(handler)


def client_with(response: httpx.Response, base_url: str = "http://gateway:8080"):
    transport = RecordingTransport(response)
    client = LLMMesh(
        api_key="client-key",
        base_url=base_url,
        http_client=httpx.Client(transport=transport),
    )
    return client, transport


def test_posts_to_the_chat_completions_endpoint_with_the_client_key():
    client, transport = client_with(httpx.Response(200, json=COMPLETION))

    client.chat_completion(model="generation-default", messages=MESSAGES)

    (request,) = transport.requests
    assert request.method == "POST"
    assert str(request.url) == "http://gateway:8080/v1/chat/completions"
    assert request.headers["Authorization"] == "Bearer client-key"


def test_trailing_slash_in_base_url_does_not_double_the_path_separator():
    client, transport = client_with(
        httpx.Response(200, json=COMPLETION), base_url="http://gateway:8080/"
    )

    client.chat_completion(model="generation-default", messages=MESSAGES)

    assert str(transport.requests[0].url) == "http://gateway:8080/v1/chat/completions"


def test_sends_model_and_messages_and_returns_the_gateway_response():
    client, transport = client_with(httpx.Response(200, json=COMPLETION))

    result = client.chat_completion(model="generation-default", messages=MESSAGES)

    assert json.loads(transport.requests[0].content) == {
        "model": "generation-default",
        "messages": MESSAGES,
    }
    assert result == COMPLETION


def test_sends_model_fallbacks_when_given():
    client, transport = client_with(httpx.Response(200, json=COMPLETION))

    client.chat_completion(
        model="generation-default",
        messages=MESSAGES,
        model_fallbacks=["gpt-4o", "generation-backup"],
    )

    body = json.loads(transport.requests[0].content)
    assert body["model_fallbacks"] == ["gpt-4o", "generation-backup"]


def test_passes_other_parameters_through_unchanged():
    client, transport = client_with(httpx.Response(200, json=COMPLETION))

    client.chat_completion(
        model="generation-default",
        messages=MESSAGES,
        temperature=0.2,
        max_tokens=50,
    )

    body = json.loads(transport.requests[0].content)
    assert body["temperature"] == 0.2
    assert body["max_tokens"] == 50


def test_rejects_streaming_until_it_is_supported():
    client, transport = client_with(httpx.Response(200, json=COMPLETION))

    with pytest.raises(NotImplementedError):
        client.chat_completion(model="generation-default", messages=MESSAGES, stream=True)

    assert transport.requests == []


def test_close_leaves_a_caller_supplied_http_client_open():
    http_client = httpx.Client(transport=RecordingTransport(httpx.Response(200, json={})))
    client = LLMMesh(api_key="client-key", base_url="http://gateway:8080", http_client=http_client)

    client.close()

    assert not http_client.is_closed


def test_context_manager_closes_the_client_it_created():
    with LLMMesh(api_key="client-key", base_url="http://gateway:8080") as client:
        http_client = client._http_client

    assert http_client.is_closed


def test_default_timeout_allows_long_completions():
    with LLMMesh(api_key="client-key", base_url="http://gateway:8080") as client:
        timeout = client._http_client.timeout

    assert (timeout.connect, timeout.read) == (5, 600)


def test_timeout_argument_sets_the_request_timeout():
    with LLMMesh(api_key="client-key", base_url="http://gateway:8080", timeout=30) as client:
        assert client._http_client.timeout.read == 30


def test_timeout_and_http_client_together_are_rejected():
    # A supplied client keeps its own timeout, so a timeout argument would be silently ignored.
    with pytest.raises(ValueError):
        LLMMesh(
            api_key="client-key",
            base_url="http://gateway:8080",
            http_client=httpx.Client(),
            timeout=30,
        )


def test_a_plain_string_for_model_fallbacks_is_rejected():
    client, transport = client_with(httpx.Response(200, json=COMPLETION))

    with pytest.raises(TypeError):
        client.chat_completion(
            model="generation-default", messages=MESSAGES, model_fallbacks="gpt-4o"
        )

    assert transport.requests == []
