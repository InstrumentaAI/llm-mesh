# Examples

## Embeddings

```python
from llm_mesh import LLMMesh

with LLMMesh(
    api_key="llm-mesh-api-key",
    base_url="http://localhost:8080",
) as client:
    result = client.embedding(
        model="embedding-default",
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
        model="review-policy",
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
