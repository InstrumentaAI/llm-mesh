import json

import httpx
import pytest

from llm_mesh import LLMMesh, ResponseStream, StreamError

BUFFERED_RESPONSE = {
    "id": "resp-1",
    "object": "response",
    "created_at": 1_800_000_000,
    "status": "completed",
    "model": "generation-model",
    "output": [],
    "usage": {"input_tokens": 4, "output_tokens": 2, "total_tokens": 6},
}


class RecordingTransport(httpx.MockTransport):
    """Answers every request with one fixed response and records the requests."""

    def __init__(self, response: httpx.Response):
        self.requests: list[httpx.Request] = []

        def handler(request: httpx.Request) -> httpx.Response:
            self.requests.append(request)
            return response

        super().__init__(handler)


def client_with(response: httpx.Response):
    transport = RecordingTransport(response)
    client = LLMMesh(
        api_key="client-key",
        base_url="http://gateway:8080",
        http_client=httpx.Client(transport=transport),
    )
    return client, transport


def sse(*events: dict) -> bytes:
    return "".join(
        f"event: {event['type']}\ndata: {json.dumps(event)}\n\n" for event in events
    ).encode()


def test_posts_to_the_responses_endpoint_with_the_client_key():
    client, transport = client_with(httpx.Response(200, json=BUFFERED_RESPONSE))

    client.response(model="generation-default", input="Hello")

    (request,) = transport.requests
    assert request.method == "POST"
    assert str(request.url) == "http://gateway:8080/v1/responses"
    assert request.headers["Authorization"] == "Bearer client-key"


def test_sends_input_and_returns_the_gateway_response():
    client, transport = client_with(httpx.Response(200, json=BUFFERED_RESPONSE))

    result = client.response(
        model="generation-default",
        input=[{"role": "user", "content": "Hello"}],
        instructions="Be concise",
    )

    assert json.loads(transport.requests[0].content) == {
        "model": "generation-default",
        "input": [{"role": "user", "content": "Hello"}],
        "instructions": "Be concise",
    }
    assert result == BUFFERED_RESPONSE


def test_sends_fallbacks_and_additional_response_parameters():
    client, transport = client_with(httpx.Response(200, json=BUFFERED_RESPONSE))

    client.response(
        model="generation-default",
        input="Hello",
        model_fallbacks=["generation-backup"],
        max_output_tokens=100,
        temperature=0.2,
    )

    assert json.loads(transport.requests[0].content) == {
        "model": "generation-default",
        "input": "Hello",
        "model_fallbacks": ["generation-backup"],
        "max_output_tokens": 100,
        "temperature": 0.2,
    }


def test_streams_native_response_events_until_the_terminal_event():
    created = {"type": "response.created", "response": {"id": "resp-1"}}
    delta = {"type": "response.output_text.delta", "delta": "Hello"}
    completed = {
        "type": "response.completed",
        "response": {"id": "resp-1", "status": "completed"},
    }
    client, transport = client_with(httpx.Response(200, content=sse(created, delta, completed)))

    stream = client.response(model="generation-default", input="Hello", stream=True)

    assert isinstance(stream, ResponseStream)
    assert list(stream) == [created, delta, completed]
    assert json.loads(transport.requests[0].content)["stream"] is True
    assert stream.response.is_closed


def test_response_error_event_raises_stream_error():
    error = {"type": "error", "code": "502", "message": "provider disconnected", "param": None}
    client, _ = client_with(httpx.Response(200, content=sse(error)))
    stream = client.response(model="generation-default", input="Hello", stream=True)

    with pytest.raises(StreamError) as caught:
        list(stream)

    assert (caught.value.code, caught.value.message) == ("502", "provider disconnected")


def test_response_stream_without_a_terminal_event_raises_stream_error():
    delta = {"type": "response.output_text.delta", "delta": "Hello"}
    client, _ = client_with(httpx.Response(200, content=sse(delta)))
    stream = client.response(model="generation-default", input="Hello", stream=True)

    with pytest.raises(StreamError, match="stream ended before"):
        list(stream)


@pytest.mark.parametrize("model_fallbacks", ["generation-backup", ("generation-backup",)])
def test_rejects_non_list_model_fallbacks(model_fallbacks):
    client, transport = client_with(httpx.Response(200, json=BUFFERED_RESPONSE))

    with pytest.raises(TypeError, match="model_fallbacks must be a list of model names"):
        client.response(
            model="generation-default",
            input="Hello",
            model_fallbacks=model_fallbacks,
        )

    assert transport.requests == []
