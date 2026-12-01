import json

import httpx
import pytest

from llm_mesh import LLMMesh, RateLimited, StreamError

MESSAGES = [{"role": "user", "content": "Hello"}]
CHUNK_1 = {"id": "c1", "choices": [{"index": 0, "delta": {"content": "Hi"}}]}
CHUNK_2 = {"id": "c1", "choices": [{"index": 0, "delta": {"content": " there"}}]}


def sse(*events: str) -> bytes:
    """Encode raw SSE event blocks, each terminated by a blank line."""
    return "".join(f"{event}\n\n" for event in events).encode()


def data(payload) -> str:
    return f"data: {payload if isinstance(payload, str) else json.dumps(payload)}"


def stream_from(body: bytes, status: int = 200, headers=None):
    requests: list[httpx.Request] = []

    def handler(request: httpx.Request) -> httpx.Response:
        requests.append(request)
        return httpx.Response(
            status,
            headers={"Content-Type": "text/event-stream", **(headers or {})},
            content=body,
        )

    client = LLMMesh(
        api_key="client-key",
        base_url="http://gateway:8080",
        http_client=httpx.Client(transport=httpx.MockTransport(handler)),
    )
    stream = client.chat_completion(model="generation-default", messages=MESSAGES, stream=True)
    return stream, requests


def test_streaming_request_asks_the_gateway_to_stream():
    stream, requests = stream_from(sse(data("[DONE]")))
    list(stream)

    assert json.loads(requests[0].content)["stream"] is True


def test_yields_each_chunk_in_order_and_stops_at_done():
    stream, _ = stream_from(sse(data(CHUNK_1), data(CHUNK_2), data("[DONE]")))

    assert list(stream) == [CHUNK_1, CHUNK_2]


def test_ignores_keep_alive_comments():
    stream, _ = stream_from(sse(":keep-alive", data(CHUNK_1), ":keep-alive", data("[DONE]")))

    assert list(stream) == [CHUNK_1]


def test_joins_multi_line_data_fields_into_one_event():
    # SSE allows one event's data to span several `data:` lines, joined with newlines.
    stream, _ = stream_from(sse('data: {"id": "c1",\ndata: "choices": []}', data("[DONE]")))

    assert list(stream) == [{"id": "c1", "choices": []}]


def test_error_before_the_stream_opens_raises_when_the_request_is_made():
    body = json.dumps(
        {
            "error": {
                "message": "rate limit exceeded",
                "type": "rate_limit_error",
                "param": None,
                "code": "rate_limit_exceeded",
            }
        }
    ).encode()

    with pytest.raises(RateLimited) as caught:
        stream_from(body, status=429, headers={"Retry-After": "3"})

    assert caught.value.retry_after == 3


def test_error_event_mid_stream_raises_stream_error_after_earlier_chunks():
    error = {"error": {"message": "upstream reset", "type": "provider_error", "code": "502"}}
    stream, _ = stream_from(sse(data(CHUNK_1), data(error)))

    received = []
    with pytest.raises(StreamError) as caught:
        for chunk in stream:
            received.append(chunk)

    assert received == [CHUNK_1]
    assert (caught.value.type, caught.value.code, caught.value.message) == (
        "provider_error",
        "502",
        "upstream reset",
    )


def test_stream_that_ends_without_done_raises_stream_error():
    stream, _ = stream_from(sse(data(CHUNK_1)))

    with pytest.raises(StreamError):
        list(stream)


def test_reading_to_the_end_closes_the_response():
    stream, _ = stream_from(sse(data(CHUNK_1), data("[DONE]")))
    list(stream)

    assert stream.response.is_closed


def test_leaving_the_with_block_early_closes_the_response():
    stream, _ = stream_from(sse(data(CHUNK_1), data(CHUNK_2), data("[DONE]")))

    with stream:
        next(iter(stream))

    assert stream.response.is_closed


class DropsAfter(httpx.SyncByteStream):
    """A response body that sends some bytes and then loses the connection."""

    def __init__(self, sent: bytes):
        self.sent = sent

    def __iter__(self):
        yield self.sent
        raise httpx.RemoteProtocolError("peer closed connection without sending complete message")


def test_usage_error_event_is_logged_and_the_stream_completes(caplog):
    # The gateway sends usage_error after the content when it cannot record token usage. The
    # answer is complete, so the caller must not be told it failed.
    usage_error = {"error": {"message": "usage store down", "type": "usage_error", "code": None}}
    stream, _ = stream_from(sse(data(CHUNK_1), data(usage_error), data("[DONE]")))

    with caplog.at_level("WARNING", logger="llm_mesh"):
        assert list(stream) == [CHUNK_1]

    assert "usage store down" in caplog.text


def test_dropped_connection_raises_stream_error_after_earlier_chunks():
    client = LLMMesh(
        api_key="client-key",
        base_url="http://gateway:8080",
        http_client=httpx.Client(
            transport=httpx.MockTransport(
                lambda _: httpx.Response(200, stream=DropsAfter(sse(data(CHUNK_1))))
            )
        ),
    )
    stream = client.chat_completion(model="generation-default", messages=MESSAGES, stream=True)

    received = []
    with pytest.raises(StreamError):
        for chunk in stream:
            received.append(chunk)

    assert received == [CHUNK_1]


def test_malformed_event_raises_stream_error():
    stream, _ = stream_from(sse("data: {not json"))

    with pytest.raises(StreamError):
        list(stream)


def test_error_event_that_is_not_an_object_raises_stream_error():
    stream, _ = stream_from(sse(data({"error": "overloaded"})))

    with pytest.raises(StreamError) as caught:
        list(stream)

    assert "overloaded" in caught.value.message


def test_a_closed_stream_yields_nothing_more():
    stream, _ = stream_from(sse(data(CHUNK_1), data(CHUNK_2), data("[DONE]")))

    with stream:
        next(iter(stream))

    assert list(stream) == []
