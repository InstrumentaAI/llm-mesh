# llm-mesh-sdk

Client SDKs for interacting with the llm-mesh LLM gateway.

## Overview

The Python SDK is currently the only implemented client library. It supports every gateway V1 API
and streaming responses over SSE.

## Structure

```
llm-mesh-sdk/
├── python/             # Python SDK
│   ├── src/llm_mesh/   # Source code
│   ├── examples/       # Usage examples
│   ├── tests/          # Unit tests
│   └── pyproject.toml  # Dependencies and project metadata
└── README.md
```

## Available SDKs

### Python
A single client for buffered and streaming requests.

[Read more →](./python/README.md)

## Installation

Install it directly from a repository checkout:

```sh
python -m pip install ./llm-mesh-sdk/python
```

## Quick Start

```python
from llm_mesh import LLMMesh

client = LLMMesh(
    api_key="llm-mesh-api-key",
    base_url="http://localhost:8080",
)

models = client.models()
```

See the [Python SDK documentation](./python/README.md) for all endpoints, fallbacks, streaming, and
error handling.
