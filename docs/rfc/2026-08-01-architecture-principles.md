---
title: 'RFC 2026-08-01-architecture-principles — Architecture Principles'
type: rfc
status: draft
owners: []
last-updated: 2026-08-01
related: ['2026-07-28-monorepo-structure', '2026-07-29-rust-native-gateway', '2026-08-01-model-routing-and-aliasing']
---

# RFC 2026-08-01-architecture-principles — Architecture Principles

**Status:** Draft, for discussion
**Date:** 2026-08-01

## The problem

Several foundational decisions cut across every llm-mesh RFC: the service model, the request flow, the request and config contract, and a shared vocabulary for who runs it versus who calls it. This RFC states them once so the other RFCs can build on them.

## Principles

### Request flow

```
  caller  ──HTTP/SSE──▶  llm-mesh gateway  ──▶  provider
 (your app,             (Rust/Axum service:      (OpenAI,
  optional SDK)          auth, routing,          Anthropic,
                         budgets, cache,         Bedrock, …)
                         audit, key custody)
```

One operator runs one gateway instance (one running deployment of the gateway), and all of that operator's internal apps are its callers.

### A service, not a library

The gateway is a shared service, not a library callers import. Some conveniences could live in a library, but the features that define the gateway can't:

- **Global budgets and rate limits** need shared state. Independent per-process libraries don't see each other. Ten app replicas each enforcing a "$500/day" cap spend $5000. Only a shared service can hold a global limit.
- **Key custody.** The service holds the provider keys so callers can't go around it. In a library, every client process needs the raw keys, and governance is only advisory, since a client can just call the provider directly.
- **Cache, audit, and governance** likewise need one point all traffic passes through.

Multiple client languages are easier this way too: the hard logic lives once in the Rust service, and each language just needs a thin HTTP client.

### SDK is sugar; the gateway enforces

Anything that must be enforced or stay consistent across callers lives in the gateway: auth, routing/aliasing, budgets, rate limits, cache, policy (which models a caller is allowed to use), audit, key custody. The SDK is optional client-side convenience (typed models, SSE parsing, clean errors). The gateway validates and enforces every request itself and does not assume the request came from our SDK, since a caller can send a raw HTTP request without it. V1 introduces a minimal control-plane API under `/admin/v1/*` for managed gateway configuration; its UI and SDK/CLI workflow remain open questions.

### API format

The gateway uses the OpenAI request and response format. This is a format choice. Internally the gateway uses its own types and can route to any provider, so the format does not mean requests go to OpenAI.

### Where configuration lives

Configuration lives in three places, by the kind of setting:

- **Gateway config:** anything enforced across many requests or callers (budgets, rate limits, retry policy, the alias table). The caller sends nothing.
- **Standard OpenAI request fields:** per-call settings OpenAI already defines (`max_tokens`, `temperature`, `stop`, `stream`). OpenAI's official library sends these natively.
- **Request `extra_body`:** per-call settings with no standard field (currently just `fallback`). Kept minimal, since each one is a non-standard field callers must handle specially.

This split (operational config in the gateway, extras via `extra_body`) is what LiteLLM and OpenRouter do. It is not invented here.

### Vocabulary

- **Operator:** the company that runs a gateway instance.
- **Caller:** an app or service that sends requests to a gateway. Callers live inside an operator.
- **Provider:** an upstream LLM API (OpenAI, Anthropic, Bedrock, etc.).
- **Tenant:** an isolated customer within one gateway instance, with budgets, keys, and data kept separate.

Three separate axes:
- **multi-provider:** routes to several providers. llm-mesh is this by definition.
- **multi-tenant:** one instance serves several isolated tenants. Out of scope for v1 (single-tenant).
- **multi-cloud:** infrastructure runs across several clouds. Separate from both.

## Non-goals

- **Multi-tenancy in v1.** Single-tenant only; revisit if a hosted offering is built.

## Alternatives considered

- **Fat multi-language SDK, no service.** Fine when there's no cross-caller enforcement (single app, trusted callers), like LiteLLM's library mode. Rejected here: it can't do global budgets, governance, audit, or key custody, and means rebuilding the hard logic in every language.

## Open questions

1. **Multi-cloud / HA.** Where does deployment topology (replicas, cloud, HA) get decided, in its own ops RFC or left to each operator? One thread back into design: a replica dying mid-stream ties to RFC-2's budget reservation.
