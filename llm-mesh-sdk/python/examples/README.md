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
