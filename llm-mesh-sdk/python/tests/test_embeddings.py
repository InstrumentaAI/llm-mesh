import json

import httpx
import pytest

from llm_mesh import LLMMesh

EMBEDDING_RESPONSE = {
    "object": "list",
    "data": [{"object": "embedding", "embedding": [0.1, 0.2], "index": 0}],
    "model": "text-embedding-3-small",
    "usage": {"prompt_tokens": 2, "total_tokens": 2},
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


def test_posts_to_the_embeddings_endpoint_with_the_client_key():
    client, transport = client_with(httpx.Response(200, json=EMBEDDING_RESPONSE))

    client.embedding(model="embedding-default", input="Hello")

    (request,) = transport.requests
    assert request.method == "POST"
    assert str(request.url) == "http://gateway:8080/v1/embeddings"
    assert request.headers["Authorization"] == "Bearer client-key"


def test_sends_input_and_returns_the_gateway_response():
    client, transport = client_with(httpx.Response(200, json=EMBEDDING_RESPONSE))

    result = client.embedding(model="embedding-default", input=["First", "Second"])

    assert json.loads(transport.requests[0].content) == {
        "model": "embedding-default",
        "input": ["First", "Second"],
    }
    assert result == EMBEDDING_RESPONSE


def test_sends_fallbacks_and_additional_embedding_parameters():
    client, transport = client_with(httpx.Response(200, json=EMBEDDING_RESPONSE))

    client.embedding(
        model="embedding-default",
        input=[[1, 2], [3, 4]],
        model_fallbacks=["embedding-backup"],
        dimensions=256,
        encoding_format="float",
        user="document-indexer",
    )

    assert json.loads(transport.requests[0].content) == {
        "model": "embedding-default",
        "input": [[1, 2], [3, 4]],
        "model_fallbacks": ["embedding-backup"],
        "dimensions": 256,
        "encoding_format": "float",
        "user": "document-indexer",
    }


@pytest.mark.parametrize("model_fallbacks", ["embedding-backup", ("embedding-backup",)])
def test_rejects_non_list_model_fallbacks(model_fallbacks):
    client, transport = client_with(httpx.Response(200, json=EMBEDDING_RESPONSE))

    with pytest.raises(TypeError, match="model_fallbacks must be a list of model names"):
        client.embedding(
            model="embedding-default",
            input="Hello",
            model_fallbacks=model_fallbacks,
        )

    assert transport.requests == []
