---
title: 'RFC 2026-07-28-monorepo-structure — llm-mesh Monorepo Structure'
type: rfc
status: draft
owners: []
last-updated: 2026-07-28
related: []
---

# RFC 2026-07-28-monorepo-structure — llm-mesh Monorepo Structure

**Status:** Draft, for discussion
**Date:** 2026-07-28

## The problem

llm-mesh is an LLM gateway that sits between applications and LLM providers (OpenAI, Anthropic, Gemini, Bedrock, etc.), handling routing, authentication, observability, retries, quotas, caching, and governance. We need to establish a monorepo structure that supports three main components:

1. **llm-mesh-gateway** - Core gateway service
2. **llm-mesh-sdk** - Python SDK for clients
3. **test-suite** - Comprehensive integration and E2E tests

The structure needs to:
- Support independent development and testing of each component
- Enable shared tooling and CI/CD pipelines
- Allow for future extensibility (new providers, features, SDK languages)
- Maintain clear separation of concerns while keeping everything in a single repository

## Proposal

### High-Level Structure

```
llm-mesh/
├── llm-mesh-gateway/       # Core gateway service (Rust + Axum)
├── llm-mesh-sdk/           # Client SDKs
│   ├── python/             # Python SDK
│   ├── typescript/         # TypeScript SDK (future)
│   └── go/                 # Go SDK (future)
├── test-suite/             # Integration & E2E tests
├── docs/                   # Documentation
│   ├── rfc/                # RFC documents
│   ├── architecture.md
│   ├── deployment.md
│   ├── api-reference.md
│   └── ...
├── scripts/                # Utility scripts
├── .github/workflows/      # CI/CD pipelines
├── docker-compose.yml      # Full stack for local dev
└── README.md
```

### llm-mesh-gateway Structure

```
llm-mesh-gateway/
├── src/
│   ├── main.rs                      # Axum application entry
│   ├── config.rs                    # Configuration management
│   ├── api/v1/                      # OpenAI-compatible API routes
│   ├── core/                        # Routing, retries, fallback, streaming
│   ├── providers/                   # Native Rust provider clients
│   ├── middleware/                  # Auth, rate limiting, tracing
│   ├── budget/                      # Cost calculation and enforcement
│   ├── cache/                       # Redis-backed cache
│   ├── storage/                     # Storage traits and implementations
│   ├── observability/               # Metrics, logging, audit events
│   └── models/                      # Request, response, and config types
├── tests/                           # Rust unit and integration tests
├── Cargo.toml
├── Dockerfile
└── README.md
```

### llm-mesh-sdk Structure

```
llm-mesh-sdk/
├── python/                          # Python SDK
│   ├── src/
│   │   └── llm_mesh_sdk/
│   │       ├── client.py            # Sync client
│   │       ├── async_client.py      # Async client
│   │       ├── streaming.py         # SSE streaming helpers
│   │       ├── types.py             # Type definitions
│   │       ├── exceptions.py        # Custom exceptions
│   │       └── models/              # Request/response models
│   │           ├── chat.py
│   │           ├── completions.py
│   │           └── embeddings.py
│   ├── examples/                    # Usage examples
│   │   ├── basic_chat.py
│   │   ├── streaming_chat.py
│   │   └── async_example.py
│   ├── tests/                       # SDK unit tests
│   ├── pyproject.toml
│   └── README.md
├── typescript/                      # TypeScript SDK (future)
├── go/                              # Go SDK (future)
└── README.md
```

### test-suite Structure

```
test-suite/
├── integration/                     # Integration tests
│   ├── test_openai_provider.py
│   ├── test_anthropic_provider.py
│   ├── test_bedrock_provider.py
│   ├── test_rate_limiting.py
│   ├── test_caching.py
│   ├── test_fallback.py
│   ├── test_retry.py
│   ├── test_streaming.py
│   └── test_auth.py
├── e2e/                             # End-to-end tests
│   ├── test_full_flow.py
│   └── test_sdk_integration.py
├── performance/                     # Performance/load tests
│   ├── test_load.py
│   └── test_concurrent.py
├── conftest.py                      # Shared pytest fixtures
├── docker-compose.test.yml          # Test environment
├── pyproject.toml
└── README.md
```

## Key Design Decisions

### 1. No LiteLLM Dependency
We are building the gateway itself from scratch rather than wrapping LiteLLM. This gives us:
- Full control over routing logic
- Custom provider adapters
- Optimized performance
- Simpler architecture

### 2. Redis for Storage (with Future PostgreSQL Migration)
**Start with Redis:**
- Authentication/API keys storage
- Rate limiting counters
- Quota tracking
- Response caching

**Data model separation:**
- Design data models with abstract storage interfaces
- Implement Redis-specific adapters
- Keep storage layer pluggable for future PostgreSQL migration
- Use separate key namespaces: `llm-mesh:auth:*`, `llm-mesh:ratelimit:*`, `llm-mesh:cache:*`

### 3. Vendor-Agnostic Observability
- Emit structured logs, metrics, traces, and audit events through stable gateway interfaces
- Keep telemetry format and instrumentation independent of any vendor or backend
- Let deployment owners select, configure, and operate their own collection, export, storage, alerting, and dashboard systems
- Preserve trace context across gateway and provider calls where supported

### 4. Multi-Language SDK Support
- Start with Python SDK (sync + async) in `llm-mesh-sdk/python/`
- Structure allows for multiple SDK languages in separate directories
- Design API to be language-agnostic (OpenAI-compatible)
- Future SDKs (TypeScript, Go, etc.) can be added under `llm-mesh-sdk/<language>/`

### 5. Monorepo Structure
- All components in single repository
- Shared tooling and CI/CD
- Independent versioning via pyproject.toml in each SDK language and gateway
- Simplified dependency management during development
- Each SDK language isolated in its own directory with separate dependencies

### 6. Transport Layer for MVP
**v1 scope:**
- REST for request/response
- SSE (Server-Sent Events) for token streaming

**Explicitly NOT in v1:**
- WebSocket support (unless specific use case: voice, interactive agents)

### 7. API Versioning
- All routes under `/v1/` prefix
- OpenAI-compatible endpoints: `/v1/chat/completions`, `/v1/completions`, `/v1/embeddings`, `/v1/models`

## Alternatives considered

### Alternative 1: Multi-repo with separate repositories
**Pros:**
- Independent release cycles
- Clearer ownership boundaries
- Separate CI/CD pipelines

**Cons:**
- Harder to coordinate changes across components
- More complex dependency management
- Overhead of managing multiple repositories

**Decision:** Rejected. Monorepo provides better developer experience and coordination for v1.

### Alternative 2: Using LiteLLM as foundation
**Pros:**
- Faster initial development
- 100+ provider support out of the box
- Mature caching, retry, fallback logic

**Cons:**
- Less control over routing and provider logic
- Additional dependency and complexity
- Harder to customize for specific needs
- We're essentially building what LiteLLM already is

**Decision:** Rejected. Build from scratch for full control.

### Alternative 3: PostgreSQL from the start
**Pros:**
- Richer query capabilities
- Better for relational data
- ACID guarantees

**Cons:**
- Overkill for v1 requirements
- Slower for rate limiting use cases
- More operational complexity

**Decision:** Rejected. Start with Redis, design for future PostgreSQL migration.

### Alternative 4: WebSocket in v1
**Pros:**
- Bidirectional communication
- Supports interactive use cases

**Cons:**
- Added complexity
- Not needed for standard LLM streaming
- SSE is simpler and sufficient for MVP

**Decision:** Rejected for v1. Add only if specific use case demands it.

## How we'll know it's working

### Success Signals

1. **Development Velocity**
   - Developers can run full stack locally with `docker-compose up`
   - New provider adapters can be added in < 1 day
   - Tests run in < 5 minutes in CI

2. **Component Independence**
   - Each component can be tested independently
   - SDK can be released without gateway changes
   - Gateway can add features without SDK changes (for compatible changes)

3. **Code Quality**
   - Clear separation of concerns (routing vs providers vs middleware)
   - Storage layer abstraction enables future PostgreSQL migration
   - API versioning supports backward compatibility

4. **Operational Metrics**
   - Deployment owners can observe request latency, error rates, and cost tracking in their chosen system
   - Logs are structured and searchable through the selected logging pipeline
   - Traces and audit events can be correlated by request ID

### Roll-back Indicators

1. Monorepo becomes unwieldy (build times > 10min, unclear ownership)
2. Redis storage model proves inadequate for production scale
3. Lack of LiteLLM integration creates significant development overhead
4. API versioning strategy causes compatibility issues

## Open questions

1. **Config Management Strategy:** Should we use YAML config files, environment variables only, or a hybrid approach?

2. **Provider Priority:** Which providers should we implement first? OpenAI + Anthropic + Bedrock, or start with just OpenAI?

3. **Semantic Caching:** Do we need semantic caching (embedding-based similarity) in v1, or just exact match caching?

4. **API Key Management:** Should API keys be scoped per-user, per-project, or both? What's the hierarchy?

5. **Cost Tracking Granularity:** Track costs at request-level, user-level, or project-level? Store in Redis or need separate DB?

6. **Retry Strategy:** Should retry logic be configurable per-provider, per-model, or global? How many retries by default?

7. **Model Aliases:** Do we need model aliasing (e.g., `company-fast` → `gpt-4`, `company-smart` → `claude-sonnet-4.5`) in v1?

8. **Guardrails Scope:** Should v1 include PII detection, content filtering, or defer to future release?

9. **Testing Strategy:** What percentage of integration tests should use real provider APIs vs mocked responses?

10. **Documentation Tooling:** Use OpenAPI/Swagger for API docs, or hand-written Markdown?
