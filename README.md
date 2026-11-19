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

### llm-mesh-control-plane
Administrative application built with TypeScript and Next.js. Manages the PostgreSQL configuration consumed by the gateway.

[Read more →](./llm-mesh-control-plane/README.md)

### llm-mesh-sdk
Client SDKs in multiple languages for interacting with the llm-mesh gateway. Python support is currently being developed.

[Read more →](./llm-mesh-sdk/README.md)

### test-suite
Comprehensive integration, E2E, and performance tests.

[Read more →](./test-suite/README.md)

## Repository Structure

```
llm-mesh/
├── llm-mesh-gateway/       # Core gateway service
├── llm-mesh-control-plane/ # Administrative control plane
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

## Local testing

### Prerequisites

Install Docker, Minikube, Helm, `kubectl`, the SQLx CLI, OpenSSL, and `curl`.
Docker must be running before starting the gateway.

Install the SQLx CLI with the version used by the gateway:

```sh
cargo install sqlx-cli \
  --version 0.8.6 \
  --no-default-features \
  --features rustls,postgres \
  --locked
```

### Start the gateway

Generate a local caller credential once:

```sh
openssl rand -hex 32
```

Create `.env` in the repository root using the generated value. This file is
ignored by Git and is loaded automatically by the local scripts:

```sh
OPENAI_API_KEY='<provider-api-key>'
OPENAI_MODEL='<chat-completions-compatible-model>'
LLM_MESH_CLIENT_API_KEY='<generated-local-client-key>'
```

Start the complete local environment:

```sh
./gateway-up
```

This starts PostgreSQL and Redis, applies migrations, configures the local test
client and model, creates the Kubernetes runtime Secret, and deploys the
gateway to Minikube. Only the SHA-256 hash of `LLM_MESH_CLIENT_API_KEY` is stored
in PostgreSQL.

Each build is deployed with an image-ID-based tag so Minikube cannot reuse an
older image with the same `dev` tag.

If another PostgreSQL server already listens on port 5432, such as Postgres.app
or a Homebrew service, migrations connect to it instead of the local container
and fail with `role "llm_mesh" does not exist`. Set a free port in `.env`:

```sh
POSTGRES_PORT=5433
```

### Send real requests

Run the manual smoke test:

```sh
./deployment/local/smoke-test.sh
```

The smoke test sends one buffered and one streaming request to the configured
provider and may incur cost.

If the Minikube node IP is not reachable from the host, expose the service in a
separate terminal:

```sh
minikube service llm-mesh-gateway \
  --profile llm-mesh \
  --namespace llm-mesh \
  --url
```

Keep that command running and pass its displayed URL to the smoke test:

```sh
GATEWAY_URL='<displayed-url>' ./deployment/local/smoke-test.sh
```

Set `OPENAI_BASE_URL` before running `./gateway-up` only when testing against a
compatible custom endpoint.

### Stop the environment

```sh
./gateway-down
```

This uninstalls the gateway Helm release, stops the Minikube profile, and
removes the PostgreSQL and Redis containers. Redis Cluster state is discarded;
PostgreSQL data is kept. Pass `--volumes` to also delete the PostgreSQL data
volume, and `--delete-cluster` to delete the Minikube profile instead of
stopping it.

## Development

(Coming soon)

## Documentation

- [Architecture Overview](./docs/architecture.md)
- [API Reference](./docs/api-reference.md)
- [Deployment Guide](./docs/deployment.md)
- [RFCs](./docs/rfc/README.md)

## License

(TBD)
