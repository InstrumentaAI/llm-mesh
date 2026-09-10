# RFC 2026-07-29-rust-native-gateway — Rust-Native Gateway

- **Start Date:** 2026-07-29
- **Author(s):** TBD
- **Status:** Draft
- **Tracking Issue / PR:** TBD

---

## 1. Executive Summary

This RFC proposes `llm-mesh-gateway`, a Rust-native, OpenAI-compatible LLM gateway built with Axum and Tokio. It routes requests to LLM providers through native Rust clients while enforcing authentication, rate limits, budgets, caching, retries, fallbacks, and portable telemetry.

Python is supported only as an external client SDK. The gateway has no embedded Python interpreter, PyO3 bridge, or Python provider-adapter dependency.

## 2. Motivation and Goals

Applications need one consistent API and policy layer across providers while retaining predictable performance and operations. A Rust-native runtime provides a single async execution model and makes streaming, error handling, packaging, and deployment easier to reason about.

- **Goals:** Provide an OpenAI-compatible REST/SSE API; implement provider clients in Rust; enforce API-key, rate-limit, and budget policies; emit vendor-agnostic logs, metrics, traces, and audit events; support a separate Python SDK.
- **Non-Goals:** Embed Python or use PyO3; offer WebSockets in v1; provide semantic caching, billing workflows, or unrestricted provider-payload passthrough.

## 3. Proposed Design

### Architecture Diagram

```text
Client or Python SDK
        ↓ HTTP / SSE
Axum API and middleware
        ↓
Auth → rate limit → route model → reserve budget → cache lookup
        ↓ cache miss
Native Rust provider client
        ↓
Provider API
        ↓
Reconcile usage/cost → audit event → cache write → response or SSE
```

### Gateway layout

```text
llm-mesh-gateway/
├── Cargo.toml
├── src/
│   ├── main.rs
│   ├── config.rs
│   ├── api/v1/             # chat, completions, embeddings, models
│   ├── middleware/         # auth, rate limits, tracing
│   ├── core/               # routing, retry, fallback, streaming
│   ├── providers/          # native provider clients
│   ├── budget/             # pricing, reservation, reconciliation
│   ├── cache/              # cache trait and Redis implementation
│   ├── storage/            # auth, rate-limit, and budget stores
│   ├── observability/      # portable telemetry and audit events
│   └── models/             # public and internal types
├── tests/
└── Dockerfile
```

### API/Schema Changes

The public API is versioned under `/v1/` and is OpenAI-compatible where practical:

- `POST /v1/chat/completions`
- `POST /v1/completions`
- `POST /v1/embeddings`
- `GET /v1/models`

Non-streaming requests use REST. Streaming responses use SSE. Provider-specific features require a reviewed, versioned extension instead of leaking provider payloads through the core API.

Provider clients implement a common async interface that normalizes requests, responses, errors, usage, and streaming events.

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

Redis is the initial shared store for API-key metadata, rate limits, budget reservations, and exact-response caching. Hard limits use atomic shared operations: reserve the estimated maximum cost before a provider call, then reconcile the reservation with actual usage after completion or cancellation.

The gateway emits structured logs, metrics, trace context, and audit events through stable interfaces. Deployment owners select and operate their own telemetry collection, export, storage, alerting, and dashboard systems.

## 4. Drawbacks and Risks

- Native provider integrations require ongoing maintenance as provider APIs change.
- Normalizing different provider capabilities can delay adoption of provider-specific features.
- Budget reservations and streaming cancellation require careful atomicity and failure handling.
- Redis availability and latency affect policy enforcement and caching; degraded-mode behavior must be defined.

## 5. Rationale and Alternatives

A Rust-native gateway is preferred because it keeps the request path in one runtime and avoids cross-language async, packaging, lifecycle, and observability complexity. Embedding Python with PyO3 was rejected because it complicates deployment and streaming while coupling gateway reliability to a second runtime. A pure HTTP-client implementation is selected over provider-specific SDK dependencies where it best preserves portability; cloud-provider integrations may use maintained Rust SDKs when required.

Using an existing gateway framework was considered but rejected for v1 because llm-mesh needs direct control over policy enforcement and its runtime model. Doing nothing leaves each application to duplicate provider integration, policy, and observability logic.

## 6. Compatibility and Migration

This is the initial gateway architecture and has no existing runtime to migrate. The Python SDK remains compatible by targeting the versioned public HTTP/SSE API rather than gateway internals. Provider clients can be introduced incrementally, starting with OpenAI; a provider integration can be disabled or rolled back independently if it fails validation.

Configuration, Redis key formats, and API extension rules must be versioned before they become persistent or externally consumed. No data migration is required for the initial release.

## 7. Unresolved Questions

1. Which provider is first after OpenAI, and what minimum normalized feature set must it support?
2. Which Redis atomic-operation strategy will enforce rate limits and budget reservations?
3. What configuration and secret-management interface should the gateway support?
4. How should provider-specific capabilities be exposed without breaking OpenAI compatibility?
5. What reproducible benchmark workload and targets define production readiness?
