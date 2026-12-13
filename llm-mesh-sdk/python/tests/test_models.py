import httpx

from llm_mesh import LLMMesh

MODEL_LIST = {
    "object": "list",
    "data": [
        {
            "id": "openai/gpt-4o",
            "object": "model",
            "created": 1_800_000_000,
            "owned_by": "openai",
            "shutdown_date": None,
        }
    ],
}


def test_gets_available_models_with_the_client_key():
    requests: list[httpx.Request] = []

    def handler(request: httpx.Request) -> httpx.Response:
        requests.append(request)
        return httpx.Response(200, json=MODEL_LIST)

    client = LLMMesh(
        api_key="client-key",
        base_url="http://gateway:8080",
        http_client=httpx.Client(transport=httpx.MockTransport(handler)),
    )

    result = client.models()

    (request,) = requests
    assert request.method == "GET"
    assert str(request.url) == "http://gateway:8080/v1/models"
    assert request.headers["Authorization"] == "Bearer client-key"
    assert request.content == b""
    assert result == MODEL_LIST
