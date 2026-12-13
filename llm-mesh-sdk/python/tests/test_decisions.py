import json

import httpx
import pytest

from llm_mesh import LLMMesh

QUESTIONS = [
    {
        "id": "requires_review",
        "prompt": "Does this request require manual review?",
        "type": "boolean",
    }
]
DECISION_RESPONSE = {
    "model": "decision-model",
    "answers": [{"id": "requires_review", "value": True}],
    "usage": {"input_tokens": 12, "output_tokens": 3, "total_tokens": 15},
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


def test_posts_to_the_decisions_endpoint_with_the_client_key():
    client, transport = client_with(httpx.Response(200, json=DECISION_RESPONSE))

    client.decision(model="review-policy", input="Approve this expense", questions=QUESTIONS)

    (request,) = transport.requests
    assert request.method == "POST"
    assert str(request.url) == "http://gateway:8080/v1/decisions"
    assert request.headers["Authorization"] == "Bearer client-key"


def test_sends_input_and_questions_and_returns_the_gateway_response():
    client, transport = client_with(httpx.Response(200, json=DECISION_RESPONSE))

    result = client.decision(
        model="review-policy",
        input=[{"role": "user", "content": "Approve this expense"}],
        questions=QUESTIONS,
    )

    assert json.loads(transport.requests[0].content) == {
        "model": "review-policy",
        "input": [{"role": "user", "content": "Approve this expense"}],
        "questions": QUESTIONS,
    }
    assert result == DECISION_RESPONSE


def test_sends_fallbacks_and_additional_decision_parameters():
    client, transport = client_with(httpx.Response(200, json=DECISION_RESPONSE))

    client.decision(
        model="review-policy",
        input="Approve this expense",
        questions=QUESTIONS,
        model_fallbacks=["review-policy-backup"],
        prompt_cache_key="expense-review",
        safety_identifier="finance-service",
    )

    assert json.loads(transport.requests[0].content) == {
        "model": "review-policy",
        "input": "Approve this expense",
        "questions": QUESTIONS,
        "model_fallbacks": ["review-policy-backup"],
        "prompt_cache_key": "expense-review",
        "safety_identifier": "finance-service",
    }


@pytest.mark.parametrize("model_fallbacks", ["review-policy-backup", ("review-policy-backup",)])
def test_rejects_non_list_model_fallbacks(model_fallbacks):
    client, transport = client_with(httpx.Response(200, json=DECISION_RESPONSE))

    with pytest.raises(TypeError, match="model_fallbacks must be a list of model names"):
        client.decision(
            model="review-policy",
            input="Approve this expense",
            questions=QUESTIONS,
            model_fallbacks=model_fallbacks,
        )

    assert transport.requests == []
