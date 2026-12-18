# Examples

## Embeddings

```python
from llm_mesh import LLMMesh

with LLMMesh(
    api_key="llm-mesh-api-key",
    base_url="http://localhost:8080",
) as client:
    result = client.embedding(
        model="local-openai/text-embedding-3-small",
        input=["First document", "Second document"],
    )

for item in result["data"]:
    print(item["embedding"])
```

## Decisions

```python
from llm_mesh import LLMMesh

with LLMMesh(
    api_key="llm-mesh-api-key",
    base_url="http://localhost:8080",
) as client:
    result = client.decision(
        model="local-openai/decision-model",
        input="Approve this expense request",
        questions=[
            {
                "id": "requires_review",
                "prompt": "Does this request require manual review?",
                "type": "boolean",
            }
        ],
    )

print(result["answers"])
```

## Responses

```python
from llm_mesh import LLMMesh

with LLMMesh(
    api_key="llm-mesh-api-key",
    base_url="http://localhost:8080",
) as client:
    response = client.response(
        model="local-openai/gpt-4o",
        input="Explain why the sky is blue",
    )

print(response["output"])
```

## Models

```python
from llm_mesh import LLMMesh

with LLMMesh(
    api_key="llm-mesh-api-key",
    base_url="http://localhost:8080",
) as client:
    models = client.models()

for model in models["data"]:
    print(model["id"])
```
