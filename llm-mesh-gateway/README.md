# llm-mesh-gateway

Core LLM gateway service built with Rust and Axum, using native provider clients.

## Overview

llm-mesh is a lightweight, high-performance LLM gateway with:
- Model routing and aliasing
- Rate limiting and budget tracking
- Cost calculation and audit logging
- SSE streaming support
- Provider fallback and retry logic
- OpenAI-compatible API

## Structure

```
llm-mesh-gateway/
├── src/                    # Rust source code
│   ├── api/                # API routes (/v1/chat/completions, etc.)
│   ├── middleware/         # Auth, rate limiting, tracing
│   ├── core/               # Routing, streaming, fallback
│   ├── budget/             # Budget tracking and cost calculation
│   ├── providers/          # Native Rust provider clients
│   ├── cache/              # Redis caching layer
│   ├── storage/            # Storage traits and implementations
│   ├── observability/      # Metrics, logging, audit events
│   └── models/             # Request/response types
├── tests/                  # Rust unit tests
├── Cargo.toml              # Rust dependencies
└── Dockerfile              # Container image
```

## Development

(Coming soon)

## Deployment

(Coming soon)
