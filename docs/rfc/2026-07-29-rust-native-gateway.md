---
title: 'RFC 2026-07-29-rust-native-gateway — Rust-Native Gateway'
type: rfc
status: draft
owners: []
last-updated: 2026-07-31
related: ['2026-07-28-monorepo-structure']
---

# RFC 2026-07-29-rust-native-gateway — Rust-Native Gateway

**Status:** Draft, for discussion  
**Date:** 2026-07-29

## Context

llm-mesh is an LLM gateway between applications and providers such as OpenAI, Anthropic, Amazon Bedrock, and Gemini. It needs an OpenAI-compatible API, predictable operations, and low gateway overhead at high concurrency.

The gateway and all provider integrations are implemented in Rust. Python is supported only as a client SDK under `llm-mesh-sdk/python`; it is not embedded in, or required by, the gateway runtime.

## Decision

Build `llm-mesh-gateway` as a Rust-native service using Axum and Tokio. Provider clients use native Rust HTTP and cloud SDK integrations behind a common trait. The gateway is deployed as one Rust service with no Python interpreter, PyO3 bridge, or Python provider-adapter dependencies.

### Why

- A single runtime removes cross-language scheduling, packaging, and observability concerns.
- Native async streams make provider-to-client SSE forwarding explicit and testable.
- Provider failures are isolated as ordinary Rust errors and can use one retry and fallback policy.
- The Python SDK remains independently versioned and consumes the public HTTP API like every other client.

## Architecture

```text
Client or SDK
    ↓ HTTP / SSE
Axum API and middleware
    ↓
Auth → rate limits → model routing → budget reservation → cache
    ↓ (cache miss)
Native Rust provider client
    ↓
Provider API
    ↓
Usage and cost reconciliation → audit event → cache write → response/SSE
```

### Gateway structure

```text
llm-mesh-gateway/
├── Cargo.toml
├── src/
│   ├── main.rs
│   ├── config.rs
│   ├── api/
│   │   └── v1/              # chat, completions, embeddings, models
│   ├── middleware/          # authentication, rate limits, tracing
│   ├── core/                # router, retry, fallback, streaming
│   ├── providers/           # trait plus OpenAI, Anthropic, Bedrock clients
│   ├── budget/              # pricing, estimates, reservations, reconciliation
│   ├── cache/               # cache trait and Redis implementation
│   ├── storage/             # auth, rate-limit, and budget stores
│   ├── observability/       # metrics, logs, traces, audit events
│   └── models/              # API and internal types
├── tests/
└── Dockerfile
```

### Provider interface

Provider implementations expose a Rust async trait. The interface separates non-streaming responses from token streams and normalizes provider errors, usage, and finish reasons before the API layer serializes OpenAI-compatible responses.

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

    async fn embeddings(
        &self,
        request: ProviderEmbeddingRequest,
    ) -> Result<ProviderEmbeddingResponse, ProviderError>;
}
```

The first provider should be OpenAI. Add Anthropic and Bedrock only after the normalized request, response, streaming, and error contracts are verified by integration tests.

## API and transport

All public endpoints are versioned under `/v1/`:

- `POST /v1/chat/completions`
- `POST /v1/completions`
- `POST /v1/embeddings`
- `GET /v1/models`

REST is used for non-streaming requests and SSE for streaming. WebSockets are out of scope for v1. The API contract is OpenAI-compatible where practical; provider-specific features require an explicit extension policy rather than leaking provider payloads through the core API.

## State and enforcement

Redis is the initial shared store for API-key metadata, rate-limit counters, budget reservations, and exact-response caching. Storage is accessed through traits so another implementation can be introduced later.

Hard budgets and rate limits must use atomic shared operations. A request reserves its estimated maximum cost before the provider call; its actual usage reconciles that reservation after completion. Failed, timed-out, and interrupted streams must release or reconcile the reservation deterministically.

Key namespaces are separated by purpose: `llm-mesh:auth:*`, `llm-mesh:ratelimit:*`, `llm-mesh:budget:*`, and `llm-mesh:cache:*`.

## Observability

Each request emits structured logs, metrics, distributed-tracing context, and one audit event. Audit records include request ID, tenant/API-key identity, requested and resolved model, provider, latency, retry/fallback outcome, usage, cost, and budget snapshot. llm-mesh remains vendor-agnostic: deployment owners select, configure, and operate their preferred telemetry collection, export, storage, alerting, and dashboard systems. Those choices must not change the gateway’s instrumentation interface.

## Python SDK

`llm-mesh-sdk/python` provides synchronous and asynchronous clients, typed request/response models, retries, and SSE helpers. It communicates only with the gateway’s public HTTP interface and has no access to provider credentials or gateway internals.

## Non-goals for v1

- Embedded Python, PyO3, or Python provider adapters
- Semantic caching
- WebSocket transport
- Organization/project budget hierarchies, billing, and approval workflows
- Provider-specific API passthrough without a reviewed extension contract

## Implementation plan

1. Establish the Cargo workspace, configuration schema, Axum health endpoint, and CI.
2. Implement OpenAI-compatible chat completions with one native OpenAI client, including SSE.
3. Add API-key authentication, Redis-backed rate limits, structured logs, and audit events.
4. Add exact caching and atomic budget reservation/reconciliation.
5. Add the Python SDK and cross-component integration tests.
6. Add provider fallback and the next provider only after benchmarks and compatibility tests pass.

## Success criteria

- The gateway runs as a single Rust container with no Python runtime dependency.
- Streaming and non-streaming OpenAI-compatible chat flows pass integration tests.
- Native provider requests, retry behavior, normalized errors, and SSE cancellation are covered by tests.
- Rate-limit and hard-budget enforcement stay correct across multiple gateway replicas.
- Gateway latency, throughput, memory, and error-rate targets are defined through a reproducible benchmark before production acceptance.

## Open questions

1. Which provider-specific features deserve a versioned API extension in v1?
2. Which Redis atomic-operation strategy will implement rate-limit and budget reservations?
3. What configuration source and secret-management interface should the gateway support?
4. Which telemetry interface and configuration surface should the first deployment support?
