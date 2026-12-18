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

Install from a repository checkout:

```sh
python -m pip install ./llm-mesh-sdk/python
```

For development:

```sh
python -m pip install -e "./llm-mesh-sdk/python[dev]"
```

## Quick Start

```python
from llm_mesh import LLMMesh

client = LLMMesh(
    api_key="llm-mesh-api-key",
    base_url="http://localhost:8080",
)

response = client.chat_completion(
    model="local-openai/gpt-4o",
    messages=[{"role": "user", "content": "Hello"}],
)
```

`base_url` is the gateway's address without `/v1`; the SDK adds the endpoint paths. Requests
time out after 10 minutes by default. Pass `timeout` in seconds to change that, or pass your own
`httpx.Client` as `http_client` to control timeouts, proxies, and connection pooling yourself.

## API

The SDK provides direct methods for each llm-mesh API:

```python
client.chat_completion(...)
client.response(...)
client.embedding(...)
client.models()
client.decision(...)
```

Create one embedding or a batch of embeddings with the same client:

```python
result = client.embedding(
    model="local-openai/text-embedding-3-small",
    input=["First document", "Second document"],
    model_fallbacks=["secondary-openai/text-embedding-3-small"],
)
```

Evaluate structured questions with the Decisions API:

```python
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
```

Use the Responses API for buffered or streamed generation:

```python
response = client.response(
    model="local-openai/gpt-4o",
    input="Explain this code",
)

for event in client.response(
    model="local-openai/gpt-4o",
    input="Explain this code",
    stream=True,
):
    print(event)
```

List the models currently available through the gateway:

```python
models = client.models()
```

Chat completions and Responses use the same client and request method with `stream=True`. They
return an iterator that keeps the HTTP connection open until the stream completes or the caller
closes it:

```python
stream = client.chat_completion(
    model="local-openai/gpt-4o",
    messages=[{"role": "user", "content": "Hello"}],
    stream=True,
)

for chunk in stream:
    print(chunk)
```

Reading the stream to the end closes the connection. To stop early, use the stream in a `with`
block, or call `stream.close()`:

```python
with client.chat_completion(
    model="local-openai/gpt-4o",
    messages=messages,
    stream=True,
) as stream:
    for chunk in stream:
        if done_reading(chunk):
            break
```

An error before streaming starts is raised by `chat_completion` itself, the same as for a buffered
request. If the stream fails after it starts, iterating raises `StreamError`. That happens when the
gateway sends an error event, or when the stream ends before the gateway finishes the response.
Chunks received before the error are valid, but the completion is incomplete.

The SDK remains a thin client. Authentication, routing, model fallbacks,
permissions, quotas, and provider selection are enforced by the gateway.

## Fallbacks and errors

Fallback models are passed with `model_fallbacks`. The gateway tries them in order if the
primary model fails:

```python
response = client.chat_completion(
    model="local-openai/gpt-4o",
    model_fallbacks=["secondary-openai/gpt-4o"],
    messages=[{"role": "user", "content": "Hello"}],
)
```

A gateway error response raises `LLMMeshError`, which carries the gateway's `status_code`,
`type`, `code`, `param`, and `message`. Two gateway limits have their own subclasses:

```python
from llm_mesh import QuotaExceeded, RateLimited

try:
    response = client.chat_completion(model="local-openai/gpt-4o", messages=messages)
except RateLimited as error:
    ...  # error.retry_after: seconds until the rate-limit window ends, or None
except QuotaExceeded:
    ...  # the token budget is used up; retrying will not help until it resets
```

The SDK does not retry. Whether and when to retry is up to the caller.

A response that is not a success, including a redirect, raises `LLMMeshError`, as does a
successful response whose body is not JSON. Failures to reach the gateway at all, such as a
refused connection or a timeout, are raised as `httpx` exceptions (`httpx.HTTPError`).

## Features

- One client for buffered and streaming requests
- SSE streaming support
- Type hints and full IDE support
- OpenAI-compatible API

The gateway's live HTTP contract is documented in the repository
[API reference](../../docs/api-reference.md).
