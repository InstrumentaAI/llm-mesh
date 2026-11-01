# llm-mesh-sdk (Python)

Python SDK for interacting with the llm-mesh LLM gateway.

## Overview

Provides both synchronous and asynchronous clients with support for streaming responses via SSE.

## Structure

```
python/
├── src/llm_mesh_sdk/   # Source code
├── examples/           # Usage examples
├── tests/              # Unit tests
└── pyproject.toml      # Dependencies and project metadata
```

## Installation

(Coming soon)

## Quick Start

```python
from llm_mesh import LLMMesh

client = LLMMesh(
    api_key="llm-mesh-api-key",
    base_url="http://localhost:8080",
)

response = client.chat_completion(
    model="gpt-4o",
    messages=[{"role": "user", "content": "Hello"}],
)
```

## API

The SDK provides direct methods for each llm-mesh API:

```python
client.chat_completion(...)
client.response(...)
client.embedding(...)
client.models()
client.decision(...)
```

The asynchronous client exposes the same methods:

```python
from llm_mesh import AsyncLLMMesh

client = AsyncLLMMesh(
    api_key="llm-mesh-api-key",
    base_url="http://localhost:8080",
)

response = await client.chat_completion(
    model="gpt-4o",
    messages=[{"role": "user", "content": "Hello"}],
)
```

Streaming uses the same request method with `stream=True`:

```python
stream = client.chat_completion(
    model="gpt-4o",
    messages=[{"role": "user", "content": "Hello"}],
    stream=True,
)

for chunk in stream:
    print(chunk)
```

The SDK remains a thin client. Authentication, routing, model fallbacks,
permissions, quotas, and provider selection are enforced by the gateway.

## Features

- Synchronous and asynchronous clients
- SSE streaming support
- Type hints and full IDE support
- OpenAI-compatible API
