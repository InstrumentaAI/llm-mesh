<h1>
  <img src="docs/assets/llm-mesh-icon.png" alt="llm-mesh gateway icon" width="56" valign="middle">
  llm-mesh
</h1>

An LLM gateway that sits between applications and LLM providers, handling routing, authentication, observability, retries, quotas, caching, and governance.

## Architecture

llm-mesh is a lightweight, high-performance LLM gateway that provides a unified OpenAI-compatible interface to multiple LLM providers (OpenAI, Anthropic, Bedrock, Gemini, etc.):

- **Model Routing** - Model aliasing and dynamic routing
- **Authentication** - API key management
- **Rate Limiting** - Request throttling per API key
- **Budget Tracking** - Cost calculation and budget enforcement (soft/hard limits)
- **Cost Tracking** - Real-time per-request cost monitoring
- **Caching** - Response caching with Redis
- **Provider Fallback** - Automatic failover between providers
- **Retry Logic** - Exponential backoff for transient failures
- **Audit Events** - Structured audit logs with cost and budget snapshots
- **Observability** - Vendor-agnostic metrics, structured logging, tracing, and audit events
- **Streaming** - SSE support for token streaming

## Components

### llm-mesh-gateway
Core gateway service built with Rust and Axum. Handles routing, middleware, budget tracking, and native provider integrations.

[Read more →](./llm-mesh-gateway/README.md)

### llm-mesh-sdk
Client SDKs in multiple languages for interacting with the llm-mesh gateway. Currently supports Python (sync + async).

[Read more →](./llm-mesh-sdk/README.md)

### test-suite
Comprehensive integration, E2E, and performance tests.

[Read more →](./test-suite/README.md)

## Repository Structure

```
llm-mesh/
├── llm-mesh-gateway/       # Core gateway service
├── llm-mesh-sdk/           # Client SDKs
│   ├── python/             # Python SDK
│   ├── typescript/         # TypeScript SDK (future)
│   └── go/                 # Go SDK (future)
├── test-suite/             # Integration & E2E tests
├── docs/                   # Documentation
│   ├── rfc/                # Architecture RFCs
│   ├── architecture.md
│   ├── deployment.md
│   └── api-reference.md
├── scripts/                # Utility scripts
├── .github/workflows/      # CI/CD pipelines
└── docker-compose.yml      # Local development stack
```

## Quick Start

(Coming soon)

## Development

(Coming soon)

## Documentation

- [Architecture Overview](./docs/architecture.md)
- [API Reference](./docs/api-reference.md)
- [Deployment Guide](./docs/deployment.md)
- [RFCs](./docs/rfc/README.md)

## License

(TBD)
