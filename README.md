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

The supported local environment uses Docker for PostgreSQL and Redis, and Minikube for the gateway
and control plane. An OIDC provider, such as a local Keycloak instance, remains an external
dependency.

The local scripts run natively on macOS and Linux. Windows is supported through WSL2 with Ubuntu;
native PowerShell and Command Prompt are not supported. See the
[Windows WSL2 setup guide](./docs/windows-wsl-setup.md) for the complete installation and startup
flow.

### Prerequisites

Install Docker, Minikube, Helm, `kubectl`, `curl`, and SQLx CLI `0.8.6`. Docker must be
running. The [local prerequisites guide](./docs/local-prerequisites.md) covers installation and a
local Keycloak configuration.

On Windows, install these packages before continuing:

1. WSL2 with Ubuntu from an elevated PowerShell terminal:

   ```powershell
   wsl --install -d Ubuntu
   ```

2. [Docker Desktop for Windows](https://docs.docker.com/desktop/setup/install/windows-install/)
   with the WSL2 backend and Ubuntu integration enabled.
3. The base Linux packages inside Ubuntu:

   ```sh
   sudo apt update
   sudo apt install -y build-essential ca-certificates curl git libssl-dev pkg-config
   ```

Install Minikube, Helm, `kubectl`, Rust, and SQLx inside WSL rather than in PowerShell. The
[Windows guide](./docs/windows-wsl-setup.md) contains the exact commands.

```sh
cargo install sqlx-cli \
  --version 0.8.6 \
  --no-default-features \
  --features rustls,postgres \
  --locked
```

### Start LLM Mesh

Create a repository-root `.env` file. It is ignored by Git.

```sh
AUTH_URL='http://localhost:3000'
AUTH_OIDC_ISSUER='<oidc-issuer-reachable-from-the-browser-and-minikube>'
AUTH_OIDC_CLIENT_ID='llm-mesh-control-plane'
AUTH_OIDC_CLIENT_SECRET='<oidc-client-secret>'
CONTROL_PLANE_AUTHORIZED_EMAILS='admin@example.com'
CONTROL_PLANE_BOOTSTRAP_ADMIN_EMAILS='admin@example.com'

# Optional until an OpenAI provider references it in the control plane.
OPENAI_API_KEY='<provider-api-key>'
```

`gateway-up` uses a fixed local-only session secret. It does not generate gateway keys or insert
providers, models, clients, permissions, quotas, or rate limits.

Raw provider credentials remain deployment inputs because the control plane stores only their
environment-variable reference. If a credential is added to `.env` after startup, rerun
`./gateway-up` to update the gateway runtime Secret.

`AUTH_URL` is the browser-facing control-plane URL used to build the OIDC callback. For local
testing, keep it at `http://localhost:3000` and register this exact callback URL with Keycloak:
`http://localhost:3000/api/auth/callback/oidc`. The `AUTH_OIDC_ISSUER` is a separate URL: it must
be reachable from the Minikube pod, so a Docker-hosted Keycloak commonly uses
`http://host.minikube.internal:8180/realms/llm-mesh`.

Build and start the complete environment:

```sh
./gateway-up
```

Expose the control plane on the same stable URL used by `AUTH_URL`:

```sh
kubectl --context llm-mesh \
  --namespace llm-mesh \
  port-forward service/llm-mesh-control-plane 3000:80
```

Open `http://localhost:3000` in the browser. Do not use `0.0.0.0` as an OIDC callback hostname.

Sign in and use the control plane to create:

1. A provider whose credential reference matches an environment variable such as
   `OPENAI_API_KEY`.
2. A model attached to that provider.
3. A gateway client with permission to use the model.
4. Any optional quota or rate-limit policy.

Copy the API key from the one-time display. Add the copied key and model catalog name to the
repository-root `.env` file:

```sh
LLM_MESH_CLIENT_API_KEY='<copied-control-plane-api-key>'
LLM_MESH_MODEL='<provider-name>/<model-name>'
```

The gateway refreshes configuration every 30 seconds. After the new client and permissions are
loaded, send one buffered and one streaming request:

```sh
./deployment/local/smoke-test.sh
```

The smoke test calls the configured provider and may incur cost. If port `5432` is already in use,
add `POSTGRES_PORT=5433` to `.env` before running `./gateway-up`.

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
- [Local prerequisites and Keycloak](./docs/local-prerequisites.md)
- [Windows WSL2 setup](./docs/windows-wsl-setup.md)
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
├── gateway-up                 # Start the complete local environment
└── gateway-down               # Stop the local gateway environment
```

## License

LLM Mesh is available under the [MIT License](./LICENSE).
