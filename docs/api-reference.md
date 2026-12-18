# Gateway API reference

The gateway exposes a V1 JSON API and OpenAI-compatible SSE streams. Unless stated otherwise, all
paths are relative to the gateway base URL.

## Authentication

Every `/v1` endpoint requires a gateway client API key:

```http
Authorization: Bearer <client-api-key>
```

Missing or invalid credentials return `401` with `WWW-Authenticate: Bearer`:

```json
{
  "error": {
    "message": "authentication credentials are missing or invalid",
    "type": "authentication_error",
    "param": null,
    "code": "invalid_api_key"
  }
}
```

Control-plane OIDC sessions are unrelated to gateway API keys.

## Endpoints

| Method | Path | Streaming | Purpose |
| --- | --- | --- | --- |
| `POST` | `/v1/chat/completions` | Yes | OpenAI-compatible chat completion |
| `POST` | `/v1/responses` | Yes | OpenAI-compatible Responses API request |
| `POST` | `/v1/embeddings` | No | Generate one or more embeddings |
| `POST` | `/v1/decisions` | No | Evaluate structured decision questions |
| `GET` | `/v1/models` | No | List enabled catalog models |
| `GET` | `/health` | No | Process liveness; no authentication |
| `GET` | `/ready` | No | Configuration and Redis readiness; no authentication |

OpenAI is currently the only implemented provider adapter.

## Model names and fallbacks

Use the model `id` returned by `GET /v1/models`. It is normally a qualified catalog name such as:

```text
local-openai/gpt-4o
```

An unqualified upstream name remains valid only when exactly one catalog entry uses it. If two
providers expose `gpt-4o`, clients must use the qualified catalog name.

Every inference endpoint accepts the optional gateway field `model_fallbacks`:

```json
{
  "model": "local-openai/gpt-4o",
  "model_fallbacks": ["secondary-openai/gpt-4o"]
}
```

The gateway tries the primary target and then each fallback sequentially. Permission is checked
for every candidate. Quota and rate-limit admission happen once, immediately before the first
permitted provider call. A streaming request can fall back while opening the upstream stream, but
not after response data has started.

For `/v1/responses`, a request containing `previous_response_id` only falls back to targets using
the same provider connection as the primary target because response IDs are connection-specific.

Responses report the concrete provider model that served the request, which may differ from the
catalog name supplied by the client.

## Chat Completions

```http
POST /v1/chat/completions
Content-Type: application/json
Authorization: Bearer <client-api-key>
```

```json
{
  "model": "local-openai/gpt-4o",
  "model_fallbacks": ["secondary-openai/gpt-4o"],
  "messages": [
    {"role": "user", "content": "Reply with one word"}
  ]
}
```

Set `stream` to `true` to receive OpenAI-compatible SSE chunks. The final event is:

```text
data: [DONE]
```

The gateway forwards common OpenAI Chat Completions fields and rejects provider credentials or
connection settings supplied in the request.

## Responses

```json
{
  "model": "local-openai/gpt-4o",
  "input": "Explain this function",
  "stream": false
}
```

The request accepts string or array input and common OpenAI Responses fields such as
`instructions`, `max_output_tokens`, `previous_response_id`, `reasoning`, `tools`, and `text`.

With `stream: true`, the gateway preserves named Responses API SSE events. Stream errors use an
`error` event.

## Embeddings

```json
{
  "model": "local-openai/text-embedding-3-small",
  "input": ["First document", "Second document"],
  "encoding_format": "float"
}
```

`input` may be a string, a list of strings, a token list, or a list of token lists. Empty input is
rejected. Optional fields include `dimensions`, `encoding_format`, and `user`.

## Decisions

```json
{
  "model": "local-openai/decision-model",
  "input": "Approve this expense request",
  "questions": [
    {
      "id": "requires_review",
      "prompt": "Does this require manual review?",
      "type": "boolean"
    }
  ]
}
```

`input` must be a string or array. `questions` must contain between 1 and 400 objects. The gateway
forwards the decision schema to the provider and returns its `answers` and token usage.

## Models

```http
GET /v1/models
Authorization: Bearer <client-api-key>
```

```json
{
  "object": "list",
  "data": [
    {
      "id": "local-openai/gpt-4o",
      "object": "model",
      "created": 1735689600,
      "owned_by": "openai",
      "shutdown_date": null
    }
  ]
}
```

The endpoint lists the enabled runtime catalog. Model permissions are enforced when an inference
request is made.

## Limits

Token quotas and request-rate policies are client-wide, not model-specific.

- Exceeded token quota: `429`, type `rate_limit_error`, code `quota_exceeded`.
- Exceeded request rate: `429`, type `rate_limit_error`, code `rate_limit_exceeded`.
- Rate-limit responses include `Retry-After` when the rejecting window has a known end.
- Redis availability failures return `503` rather than allowing an unaccounted request.

Token usage comes from the provider response. V1 does not reserve estimated output tokens before
the provider call, so concurrent requests can briefly exceed a quota before final usage updates
are visible.

## Errors

Buffered errors use this envelope:

```json
{
  "error": {
    "message": "human-readable message",
    "type": "invalid_request_error",
    "param": null,
    "code": null
  }
}
```

Common statuses are:

| Status | Meaning |
| --- | --- |
| `400` | Invalid JSON, invalid request, unknown model, or provider-rejected request |
| `401` | Missing or invalid gateway API key |
| `403` | No permitted primary or fallback model remains |
| `429` | Client quota, client rate limit, or provider rate limit exceeded |
| `502` | Provider authentication or unclassified provider failure |
| `503` | Provider, configuration, Redis, or provider adapter unavailable |
| `504` | Provider timeout |

An error after streaming has started is sent as an SSE error payload because the HTTP status has
already been committed.

## V1 compatibility boundary

The gateway does not yet enforce whether a catalog model supports the selected endpoint. For
example, it can route an embeddings model to Chat Completions and let the provider reject it.
Model capability validation is planned separately.
