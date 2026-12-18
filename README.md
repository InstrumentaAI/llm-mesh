<h1>
  <img src="docs/assets/llm-mesh-icon.png" alt="LLM Mesh icon" width="56" valign="middle">
  LLM Mesh
</h1>

LLM Mesh is an open-source LLM gateway and control plane. Applications call one authenticated
data-plane API while operators manage providers, models, clients, permissions, quotas, and rate
limits through a separate administrative application.

## Current V1 capabilities

- OpenAI-compatible Chat Completions, Responses, Embeddings, and Models APIs
- OpenAI-compatible Decisions API support
- Buffered and Server-Sent Events (SSE) responses
- API-key authentication for gateway clients
- PostgreSQL-backed providers, model catalog, client credentials, and permissions
- Sequential caller-supplied model fallbacks
- Client-level token quotas and fixed-window request rate limits backed by Redis
- Runtime configuration reloads without restarting the gateway
- OIDC-authenticated control plane with administrator, developer, and viewer roles
- Container and Helm deployment definitions for the gateway, control plane, and migrations

OpenAI is currently the only implemented provider adapter. See the
[gateway limitations](./llm-mesh-gateway/README.md#current-v1-limitations) for the remaining V1
boundaries.

## Components

| Component | Purpose |
| --- | --- |
| [Gateway](./llm-mesh-gateway/README.md) | Rust and Axum data plane for authentication, policy enforcement, routing, provider calls, streaming, and usage limits |
| [Control plane](./llm-mesh-control-plane/README.md) | TypeScript and Next.js administrative application that manages PostgreSQL configuration |
| [Python SDK](./llm-mesh-sdk/python/README.md) | Thin client for all gateway V1 APIs and streaming |
| [PostgreSQL schema](./database/postgres/README.md) | Shared durable contract consumed by the gateway and control plane |
| [Helm charts](./charts) | Kubernetes deployment definitions for migrations, the gateway, and the control plane |

Read the [architecture overview](./docs/architecture.md) for the complete request and
configuration flow.

## Local testing

The supported local environment uses Docker for PostgreSQL and Redis, and Minikube for the
gateway.

### Prerequisites

Install Docker, Minikube, Helm, `kubectl`, OpenSSL, `curl`, and SQLx CLI `0.8.6`. Docker must be
running.

```sh
cargo install sqlx-cli \
  --version 0.8.6 \
  --no-default-features \
  --features rustls,postgres \
  --locked
```

### Start the gateway

Generate a local client key:

```sh
openssl rand -hex 32
```

Create a repository-root `.env` file. It is ignored by Git.

```sh
OPENAI_API_KEY='<provider-api-key>'
OPENAI_MODEL='<chat-completions-compatible-model>'
LLM_MESH_CLIENT_API_KEY='<generated-local-client-key>'
```

Start the environment and send one buffered and one streaming request:

```sh
./gateway-up
./deployment/local/smoke-test.sh
```

The smoke test calls the configured provider and may incur cost. If port `5432` is already in
use, add `POSTGRES_PORT=5433` to `.env` before running `./gateway-up`.

If the Minikube node IP is not reachable, expose the service in another terminal:

```sh
minikube service llm-mesh-gateway \
  --profile llm-mesh \
  --namespace llm-mesh \
  --url
```

Then pass the displayed URL to the smoke test:

```sh
GATEWAY_URL='<displayed-url>' ./deployment/local/smoke-test.sh
```

Stop the local environment with:

```sh
./gateway-down
```

Pass `--volumes` to remove PostgreSQL data, or `--delete-cluster` to delete the Minikube profile.

## Documentation

- [Documentation index](./docs/README.md)
- [Architecture](./docs/architecture.md)
- [API reference](./docs/api-reference.md)
- [Deployment guide](./docs/deployment.md)
- [Documentation versioning](./docs/documentation-versioning.md)
- [RFC index](./docs/rfc/README.md)

Documentation is versioned with the code. Select `main`, a `release/*` branch, or a version tag in
GitHub to read the matching documentation.

## Repository structure

```text
llm-mesh/
├── charts/                    # Helm charts
├── database/postgres/         # SQLx migrations and migration image
├── deployment/local/          # Local setup and smoke-test scripts
├── docs/                      # Current documentation and RFCs
├── llm-mesh-control-plane/    # Administrative application
├── llm-mesh-gateway/          # Rust data plane
├── llm-mesh-sdk/python/       # Python SDK
├── test-suite/                # Future cross-component test suite
├── compose.yaml               # Local PostgreSQL and Redis services
├── gateway-up                 # Start the local gateway environment
└── gateway-down               # Stop the local gateway environment
```

## License

LLM Mesh is available under the [MIT License](./LICENSE).
