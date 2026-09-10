---
title: 'RFC 2026-09-04-provider-integration — Provider Integration'
type: rfc
status: draft
owners: []
last-updated: 2026-09-04
related: ['2026-07-29-rust-native-gateway', '2026-08-01-architecture-principles', '2026-08-01-model-routing-and-aliasing', '2026-08-04-root-service-and-user-interface', '2026-08-08-gateway-configuration-management']
---

# RFC 2026-09-04-provider-integration — Provider Integration

**Status:** Draft, for discussion
**Date:** 2026-09-04

## The problem

The gateway serves one OpenAI-shaped API and routes to several providers. Each provider has a different wire format, streaming protocol, error model, credential scheme, and capability set. Something has to turn a resolved target (`{ provider, provider_model }` from [model-routing-and-aliasing](./2026-08-01-model-routing-and-aliasing.md)) into a concrete provider call and turn the provider's answer back into the gateway's response shape.

This RFC defines that layer: the common provider interface, the gateway's internal request and response types, how OpenAI and Anthropic map to them, streaming, errors, how capability differences are handled, and where credentials come from.

Scope is OpenAI and Anthropic through native Rust HTTP clients. Bedrock, Gemini, and other providers are out of scope here and follow the same interface later.

## Proposal

### The provider interface

Every provider is one implementation of a single trait. The trait is the only thing the rest of the gateway calls; nothing outside a provider implementation knows a provider's wire format. This extends the trait sketched in [rust-native-gateway](./2026-07-29-rust-native-gateway.md).

```rust
#[async_trait]
pub trait Provider: Send + Sync {
    async fn chat_completion(
        &self,
        request: ProviderChatRequest,
    ) -> Result<ProviderChatResponse, ProviderError>;

    async fn chat_completion_stream(
        &self,
        request: ProviderChatRequest,
    ) -> Result<ProviderEventStream, ProviderError>;
}
```

An implementation does four things: translate `ProviderChatRequest` into the provider's wire request, make the HTTP call with the provider's auth scheme, translate the provider's response or event stream back into the gateway types, and translate provider failures into `ProviderError`. `/v1/completions` and `/v1/embeddings` follow the same pattern with their own request and response types and are not detailed here.

### Internal types

The gateway owns its request and response types. They are modeled on OpenAI's structure but are the gateway's own Rust types. The base schema lives in the gateway's code, not in caller input or runtime configuration: changing it is a code change that is built and deployed, unlike aliases and provider settings, which are runtime configuration (see [gateway-configuration-management](./2026-08-08-gateway-configuration-management.md)). A field OpenAI adds later is not automatically part of the base schema. The base is OpenAI-shaped, extended with gateway-defined neutral fields for capabilities OpenAI does not have (see Capability differences).

The gateway defines an explicit set of **base fields for both the request and the response**. These are the fields the gateway supports directly for every provider — widely available parameters such as `model`, `messages`, `temperature`, `max_tokens`, and `stop`. A base field is validated and mapped by every provider adapter. Any field outside this base set travels in `extra` (see Capability differences); the gateway does not support it directly and does not guarantee it reaches or returns from any given provider.

The Rust types shown throughout this RFC are illustrative. They fix the shape and semantics — a per-operation base set plus `extra` for each request and response, one common error type carrying a category, one normalized stream event — not the exact field list, which is settled in implementation.

Each gateway operation (chat, completions, embeddings) has its own request and
response type. There is no single generic request type: the operations differ in
their base fields, so one shared struct would be a bag of optionals. Every type
carries its own base fields plus an `extra` for provider-specific data (see
Capability differences). A provider need not support every operation (for
example, Anthropic has no native embeddings endpoint).

```rust
// Chat completions
pub struct ChatRequest {
    pub model: String,             // concrete provider_model, already resolved by routing
    pub messages: Vec<Message>,
    pub max_tokens: Option<u32>,
    pub temperature: Option<f32>,
    pub stop: Option<Vec<String>>,
    pub stream: bool,
    pub tools: Option<Vec<Tool>>,
    pub extra: Extra,              // provider-targeted passthrough, see below
}
pub struct ChatResponse {
    pub id: String,
    pub model: String,             // concrete provider_model that served the request
    pub choices: Vec<Choice>,
    pub usage: Usage,
    pub extra: serde_json::Value,  // provider output with no base-field slot
}

// Completions (legacy, plain-prompt)
pub struct CompletionRequest {
    pub model: String,
    pub prompt: String,
    pub max_tokens: Option<u32>,
    pub temperature: Option<f32>,
    pub stop: Option<Vec<String>>,
    pub stream: bool,
    pub extra: Extra,
}
pub struct CompletionResponse {
    pub id: String,
    pub model: String,
    pub choices: Vec<Choice>,
    pub usage: Usage,
    pub extra: serde_json::Value,
}

// Embeddings (text -> vector)
pub struct EmbeddingRequest {
    pub model: String,
    pub input: Vec<String>,
    pub extra: Extra,
}
pub struct EmbeddingResponse {
    pub model: String,
    pub embeddings: Vec<Vec<f32>>,
    pub usage: Usage,
    pub extra: serde_json::Value,
}
```

The public `/v1/*` API speaks OpenAI's wire format. The API layer translates each OpenAI wire request into its gateway request type and the gateway response type back into the OpenAI wire response. Because the internal types are OpenAI-shaped, this translation is near-identity. The provider implementations translate between these internal types and each provider's wire format.

### Provider adapters: OpenAI and Anthropic

Each adapter targets a fixed provider API contract. The pinning mechanism differs per provider, because the two providers expose versioning differently:

- **Anthropic** exposes an explicit API version through the required `anthropic-version` request header (current value `2023-06-01`). The adapter sets this header, which pins the API behavior independently of any model or SDK.
- **OpenAI's** direct API (`api.openai.com/v1`) has no version header or parameter; the REST surface is `v1` and evolves additively. Stability comes instead from dated model snapshots (for example `gpt-4o-2024-08-06` rather than the floating `gpt-4o`), resolved by model routing, together with the adapter written against the `/v1/chat/completions` contract. (Azure OpenAI has a separate `api-version` parameter and is out of scope.)

The gateway does not depend on either provider's official client SDK; pinning is of the API contract, not a client library.

Provider APIs evolve continuously, but additively far more often than breaking. Pinning the contract per adapter insulates the gateway: an upstream change does not reach it until the pinned contract is deliberately updated. New provider fields land in `extra` without a schema change; adopting one into the core schema is deliberate work (see Capability differences). The cost is that new capabilities are not adopted automatically.

The OpenAI adapter is a near-identity mapping because the internal types are OpenAI-shaped. The Anthropic adapter performs real translation. The concrete differences the Anthropic adapter absorbs:

| Concern | OpenAI wire | Anthropic wire | Adapter action |
|---|---|---|---|
| Endpoint | `POST /v1/chat/completions` | `POST /v1/messages` | Fixed per adapter |
| Auth | `Authorization: Bearer <key>` | `x-api-key: <key>` + `anthropic-version: <date>` | Set provider auth headers |
| System prompt | `system` role inside `messages[]` | top-level `system` string | Extract system messages into top-level `system` |
| Messages | roles `system`/`user`/`assistant`, string or parts | `user`/`assistant` turns, content blocks, must alternate | Map to turns and content blocks |
| `max_tokens` | optional | required | Supply from request; if absent, apply a configured per-model default |
| Tools | `tools` (function), `tool_calls` | `tools` (`input_schema`), `tool_use` / `tool_result` blocks | Map tool schema and tool-call/result blocks |
| Stop reason | `finish_reason`: `stop` / `length` / `tool_calls` / `content_filter` | `stop_reason`: `end_turn` / `max_tokens` / `stop_sequence` / `tool_use` | Map to `finish_reason` |
| Usage | `usage.prompt_tokens` / `completion_tokens` | `usage.input_tokens` / `output_tokens` | Map to gateway `Usage` |

The `max_tokens` default is per model and comes from provider configuration, not from the caller. The value used is reported in the response.

### Capability differences: the `extra` namespace

Core schema fields are validated strictly. Any field a caller sends that is not a core schema field, and any provider output that has no core schema slot, travels in a single explicit `extra` namespace. `extra` is the only open field; unknown fields outside `extra` are rejected. This keeps the core contract closed and gives one defined place for provider-specific data, in both directions.

- **Request.** `extra` is provider-targeted. Its keys are merged into the target provider's wire request at a defined inject point. Gateway-controlled fields always win: `extra` cannot set or override `model`, `stream`, authentication, or routing.
- **Response.** Provider output that the core response schema has no field for is collected into the response `extra`, untranslated.
- **Dropping is part of the contract.** `extra` is provider-targeted. If the serving provider does not support an `extra` field — most commonly on failover to another provider (see [model-routing-and-aliasing](./2026-08-01-model-routing-and-aliasing.md)) — the field is silently dropped and the request proceeds. The API specification states this. Base fields are never dropped.

**Promotion.** Moving a field from `extra` into the core schema is the only path to first-class support. Promotion is a deliberate, versioned, per-capability decision. A promoted field becomes a core schema field, every provider implementation maps it, and it survives fallback. This RFC defines the path, not a list of fields to promote. A capability that exists across several providers (for example reasoning output or prompt caching) is a promotion candidate; a capability unique to one provider stays in `extra`.

The model, stated as two axes and two mechanisms:

| | Specific to one provider | General across providers |
|---|---|---|
| Mechanism | `extra` namespace, untranslated | promoted core schema field, mapped by every adapter |
| Survives fallback | no | yes |
| Cost | caller is provider-locked for that field | design and code in every adapter |

### Streaming

Non-streaming requests use REST. Streaming responses use SSE, per [root-service](./2026-08-04-root-service-and-user-interface.md). The gateway defines one normalized stream event type. Each adapter translates its provider's stream into that type.

```rust
pub enum ProviderStreamEvent {
    Delta(ChatCompletionChunk), // incremental content, OpenAI-shaped chunk
    Usage(Usage),               // token usage, typically at end of stream
    Extra(serde_json::Value),   // provider-specific stream output with no core slot
    Done,
}
```

The OpenAI adapter maps `chat.completion.chunk` events to `Delta` and the terminating `[DONE]` to `Done`. The Anthropic adapter maps its event sequence — `message_start`, `content_block_start` / `content_block_delta` / `content_block_stop`, `message_delta`, `message_stop` — into the same events: content deltas become `Delta`, the `message_delta` usage and stop reason become `Usage` and set the final `finish_reason`, and `message_stop` becomes `Done`.

Usage in a stream arrives at the end. Anthropic reports it in `message_delta`. OpenAI reports it only when the request sets `stream_options.include_usage`; the OpenAI adapter sets this so usage is available for cost reconciliation. Cost reconciliation against reserved budget is defined in [rust-native-gateway](./2026-07-29-rust-native-gateway.md).

Mid-stream failure handling, cancellation, and partial-usage reconciliation are streaming and budget concerns owned by [rust-native-gateway](./2026-07-29-rust-native-gateway.md). This RFC requires only that an adapter can represent a provider's mid-stream error within the normalized stream.

### Errors

The gateway defines one error type. Each adapter maps the provider's HTTP status and error body to it. Callers and the routing and retry logic see one error shape regardless of provider.

```rust
pub struct ProviderError {
    pub kind: ProviderErrorKind,
    pub provider: String,
    pub status: Option<u16>,
    pub message: String,
}

pub enum ProviderErrorKind {
    Authentication,       // bad or missing provider credential
    InvalidRequest,       // request rejected by the provider (4xx, not auth or rate limit)
    RateLimit,            // provider rate limit or quota
    Overloaded,           // provider temporarily overloaded
    ProviderUnavailable,  // 5xx or connection failure
    Timeout,              // no response within the configured timeout
    Unknown,
}
```

This RFC defines the error categories; the retry policy ([rust-native-gateway](./2026-07-29-rust-native-gateway.md)) and cross-provider failover ([model-routing-and-aliasing](./2026-08-01-model-routing-and-aliasing.md)) decide what to do with them.

### Credentials and configuration

Provider credentials and per-provider settings come from gateway configuration, defined in [gateway-configuration-management](./2026-08-08-gateway-configuration-management.md). This RFC does not define its own credential or configuration store.

A provider implementation needs a base URL, a credential reference, a pinned provider API version, and request timeouts. These are delivered through the validated in-memory configuration snapshot, read through the `ProviderConfigurationProvider` interface, not from a file or a database query on the request path. Plaintext provider keys are never stored in configuration; configuration holds a secret reference, and the deployment environment supplies the secret material through the operator's secret manager.

Provider keys are held by the gateway and are never returned to a caller, per [architecture-principles](./2026-08-01-architecture-principles.md) (key custody).

## Non-goals

- Providers other than OpenAI and Anthropic; others adopt this interface later.
- Provider-specific SDK dependencies; providers use native Rust HTTP clients (per [rust-native-gateway](./2026-07-29-rust-native-gateway.md)), not the official OpenAI or Anthropic SDKs.
- Unrestricted provider-payload passthrough; passthrough is the single `extra` namespace only.
- Automatic adoption of new provider or OpenAI fields; promotion into the core schema is a deliberate, versioned decision.

## Alternatives considered

- **Fully neutral internal types.** A provider-agnostic internal model with OpenAI and Anthropic as equal adapters over it. Rejected: every provider, including OpenAI, still has its own adapter regardless — all providers implement the same `Provider` trait, for consistency and extensibility. The rejection is only about the internal type shape. Because the public API is already OpenAI-shaped, OpenAI-shaped internal types make the OpenAI adapter's translation near-identity and confine substantial translation to non-OpenAI adapters. A neutral model would add translation on every adapter, OpenAI's included, for no current gain.
- **Reject any request using a param the target provider cannot represent.** Rejected as the default: a cross-provider fallback would reject a request that was valid for the primary target. Core fields are validated strictly; non-core fields ride in `extra` and are dropped best-effort when the serving provider does not support them.

## How we'll know it's working

- OpenAI's official library, using a core model name and core fields, works unchanged against the gateway.
- An Anthropic-only field sent in `extra` reaches Anthropic, and Anthropic output with no core slot is returned in the response `extra`.
- A request whose `extra` targets OpenAI, when it fails over to Anthropic, drops the non-applying `extra` fields and still completes.
- A provider failure surfaces as one `ProviderError` shape, with transient and terminal failures distinguishable by `kind`.
- Streaming works for both OpenAI and Anthropic through the one normalized stream event type, and end-of-stream usage is available for cost reconciliation.

## Open questions

1. Where the request `extra` merges into each provider's wire body: a top-level merge, a nested object, or a per-provider location.
2. Whether provider-specific streaming output (for example Anthropic thinking deltas) is surfaced as `ProviderStreamEvent::Extra` or only collected into the final response `extra`.
3. The minimum normalized feature set a new provider must support before it can be enabled (from [rust-native-gateway](./2026-07-29-rust-native-gateway.md)).
4. Whether request timeouts and same-target retry limits are owned here per provider or by the retry policy in [rust-native-gateway](./2026-07-29-rust-native-gateway.md).
5. Whether `/v1/completions` and `/v1/embeddings` extend the `Provider` trait or use separate traits.
6. The Anthropic `max_tokens` default: a fixed gateway default, a per-model configured value, or required from the caller.
