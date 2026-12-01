# llm-mesh-sdk (Python)

Python SDK for interacting with the llm-mesh LLM gateway.

## Overview

Provides one client for buffered and streaming responses via SSE.

## Structure

```
python/
├── src/llm_mesh/       # Source code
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

Streaming uses the same client and request method with `stream=True`. It returns
an iterator that keeps the HTTP connection open until the stream completes or
the caller closes it:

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

## Fallbacks and errors

Fallback models are passed with `model_fallbacks`. The gateway tries them in order if the
primary model fails:

```python
response = client.chat_completion(
    model="generation-default",
    model_fallbacks=["gpt-4o"],
    messages=[{"role": "user", "content": "Hello"}],
)
```

A gateway error response raises `LLMMeshError`, which carries the gateway's `status_code`,
`type`, `code`, `param`, and `message`. Two gateway limits have their own subclasses:

```python
from llm_mesh import QuotaExceeded, RateLimited

try:
    response = client.chat_completion(model="generation-default", messages=messages)
except RateLimited as error:
    ...  # error.retry_after: seconds until the rate-limit window ends, or None
except QuotaExceeded:
    ...  # the token budget is used up; retrying will not help until it resets
```

The SDK does not retry. Whether and when to retry is up to the caller.

## Features

- One client for buffered and streaming requests
- SSE streaming support
- Type hints and full IDE support
- OpenAI-compatible API
