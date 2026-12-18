# LLM Mesh Gateway

The LLM Mesh Gateway is the Rust and Axum data plane for LLM Mesh. It authenticates clients,
enforces request policies, routes requests to configured providers, applies usage limits, and
returns buffered or streaming responses.

## Capabilities

- API-key client authentication
- PostgreSQL-backed runtime configuration
- Periodic configuration reloads without restarting the gateway
- Model discovery and client-model permissions
- Sequential model fallback
- Client-level token quotas
- Client-level fixed-window rate limiting
- Redis-backed quota and rate-limit counters
- Runtime provider construction using database configuration and environment-based credentials
- Buffered and Server-Sent Events (SSE) responses
- Graceful shutdown with in-flight request draining
- Liveness and readiness endpoints

## API endpoints

| Method | Path | Description |
| --- | --- | --- |
| `POST` | `/v1/chat/completions` | Create a buffered or streaming chat completion |
| `POST` | `/v1/responses` | Create a buffered or streaming Responses API request |
| `POST` | `/v1/embeddings` | Generate embeddings |
| `POST` | `/v1/decisions` | Execute a decision-model request |
| `GET` | `/v1/models` | List the enabled models in the current catalog |
| `GET` | `/health` | Report process liveness |
| `GET` | `/ready` | Report configuration and Redis readiness |

All `/v1` endpoints require a client API key:

```http
Authorization: Bearer <client-api-key>
```

The `/health` and `/ready` operational endpoints do not require client authentication.

## Request lifecycle

Each inference request follows the same high-level flow:

```text
Client authentication
  -> model and fallback resolution
  -> client-model permission check
  -> token-quota validation
  -> rate-limit admission
  -> provider request
  -> usage-counter update
  -> response
```

Model requests should normally use the qualified catalog name returned by `GET /v1/models`, for
example `local-openai/gpt-4o`. An unqualified upstream name is accepted only when it identifies one
catalog entry. If multiple provider connections expose the same upstream model, the qualified name
is required.

The primary model and its configured fallbacks are attempted sequentially. Model permission is
checked for every candidate. A streaming request can fall back when opening the upstream stream
fails, but it cannot switch providers after response streaming has started.

Clients supply fallbacks per request using the optional `model_fallbacks` field. The gateway tries
the primary `model` first, followed by each fallback in the supplied order:

```json
{
  "model": "local-openai/gpt-4o",
  "model_fallbacks": ["secondary-openai/gpt-4o", "tertiary-openai/gpt-4o"],
  "messages": [{"role": "user", "content": "Hello"}]
}
```

All inference endpoints support the same sequential fallback field. Responses containing a
`previous_response_id` only fall back within the primary provider connection because response IDs
are connection-specific.

## Runtime configuration

PostgreSQL is the source of truth for clients, providers, models, client-model permissions,
token-budget policies, and rate-limit policies. The gateway loads validated configuration into
in-memory snapshots at startup and refreshes it every 30 seconds. If a refresh fails, the last
valid snapshot for that configuration domain remains active.

Provider secrets are not stored in PostgreSQL. A provider record stores the name of an
environment variable, such as `OPENAI_API_KEY`, and the gateway resolves that variable when it
constructs the provider adapter.

Redis stores runtime budget-policy data, token-usage counters, and rate-limit counters.

## Environment variables

| Variable | Required | Description |
| --- | --- | --- |
| `DATABASE_URL` | Yes | PostgreSQL connection string |
| `REDIS_CLUSTER_NODES` | Yes | Comma-separated Redis Cluster seed URLs |
| Provider credential variables | Yes | Variables referenced by provider records, such as `OPENAI_API_KEY` |
| `REDIS_CLUSTER_RETRIES` | No | Redis command retry count; defaults to `5` |
| `USAGE_STORE_TYPE` | No | Runtime usage store; currently only `redis` is supported |
| `RUST_LOG` | No | Rust tracing filter; defaults to `info` |

The gateway listens on `0.0.0.0:8080`.

## Local end-to-end testing

The supported local environment runs PostgreSQL and Redis with Docker and deploys the gateway and
control plane to Minikube. From the repository root:

```sh
./gateway-up
```

Create the provider, model, gateway client, and model permissions in the control plane. Then copy
the one-time API key into `LLM_MESH_CLIENT_API_KEY`, set `LLM_MESH_MODEL` to the model catalog name,
and run:

```sh
./deployment/local/smoke-test.sh
./gateway-down
```

The smoke test sends real buffered and streaming Chat Completions requests to the configured
provider and may incur cost. The gateway can take up to 30 seconds to load a newly created client.

See the repository [local testing guide](../README.md#local-testing) for prerequisites, `.env`
configuration, Minikube access, and cleanup options.

## Kubernetes deployment

The repository provides a gateway Dockerfile and Helm chart. PostgreSQL migrations are run through
the separate migration image and chart before upgrading the gateway.

See the repository [deployment guide](../docs/deployment.md) for image builds, Secrets, migration
order, Redis configuration, and Helm commands.

## Development checks

Run the gateway checks from this directory:

```sh
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
```

Redis integration tests are ignored by default because they require a running Redis Cluster. For
the local cluster, run:

```sh
REDIS_CLUSTER_NODES=redis://127.0.0.1:7002 cargo test -- --ignored
```

## Source structure

```text
llm-mesh-gateway/
├── src/
│   ├── api/v1/          # V1 handlers and request/response models
│   ├── configuration/   # PostgreSQL loaders and snapshot publication
│   ├── middleware/      # Client authentication middleware
│   ├── providers/       # Native provider adapters
│   ├── services/        # Authentication, routing, permissions, and limits
│   ├── stores/          # PostgreSQL and Redis implementations
│   ├── app_state.rs     # Shared request dependencies
│   ├── application.rs   # Startup, reload worker, server, and shutdown
│   └── routes.rs        # HTTP route composition
├── tests/               # Integration tests
├── Cargo.toml           # Rust package and dependencies
└── Dockerfile           # Gateway container image
```

## Current V1 limitations

- OpenAI is currently the only implemented provider adapter.
- Durable usage history, cost accounting, audit events, and metrics exporters are not yet
  implemented.
- Token-quota accounting is eventually consistent because usage is recorded after provider
  completion.
- Endpoint-specific model capability validation is not yet enforced.
- Alias configuration does not yet have durable storage.
- Configuration domains reload independently rather than as one atomic configuration generation.

The [API reference](../docs/api-reference.md) is the live gateway contract. RFCs record design
decisions and may describe work that is not yet implemented.
