# Architecture

LLM Mesh separates the high-volume data plane from the administrative control plane while sharing
one PostgreSQL schema as their durable contract.

```text
                         human administrator
                                  |
                                  | OIDC session
                                  v
                     +--------------------------+
                     |      Control plane       |
                     | providers, models,       |
                     | clients and permissions  |
                     +------------+-------------+
                                  |
                                  | writes configuration
                                  v
+----------------+      +---------+----------+       +------------------+
| Migration Job  |----->|     PostgreSQL     |<------| Gateway loaders  |
| SQLx schema    |      | durable config     |       | every 30 seconds |
+----------------+      +--------------------+       +--------+---------+
                                                               |
application                                                    | publishes
    |                                                          v
    | Bearer API key                              +------------------------+
    +-------------------------------------------->| Gateway request path   |
                                                 | in-memory snapshots    |
                                                 +-----+-------------+----+
                                                       |             |
                                             counters  |             | provider call
                                                       v             v
                                                    Redis         OpenAI
```

## Gateway data plane

The Rust gateway owns the inference request lifecycle:

1. Authenticate the client API key.
2. Resolve the requested model and ordered fallbacks.
3. Check client-model permission for each candidate.
4. Validate the client's token quota.
5. Admit the request through the client's request rate limit.
6. Call the configured provider adapter.
7. Record provider-reported token usage.
8. Return a buffered response or forward SSE events.

The gateway currently includes one provider adapter: OpenAI. Provider records still use unique
connection IDs, so multiple OpenAI connections can be configured independently.

## Runtime configuration

PostgreSQL is the source of truth for:

- gateway clients and API-key hashes;
- providers and credential references;
- models and catalog names;
- client-model permissions;
- client token-budget policies;
- client request-rate policies;
- control-plane users and client assignments.

The gateway loads each configuration domain into an immutable in-memory snapshot at startup and
refreshes it every 30 seconds. Requests read snapshots without querying PostgreSQL. If a reload
fails validation, that domain retains its last valid snapshot.

Configuration domains currently publish independently. A single PostgreSQL generation is not yet
published atomically across every domain.

Provider secrets are never stored in PostgreSQL. A provider row stores an environment-variable
name such as `OPENAI_API_KEY`; the provider loader resolves that variable while constructing the
adapter.

## Redis runtime state

Redis holds shared state needed across gateway replicas:

- token-usage counters;
- active budget-policy data;
- fixed-window request-rate counters.

Token quotas are checked before a provider call and updated from the provider's final usage after
the call. V1 accounting is therefore eventually consistent: concurrent requests can briefly pass
the pre-call check before all final usage has been recorded.

## Model resolution and permissions

Every model has a stable UUID for authorization, an upstream provider model name, and a unique
catalog name derived from its provider connection, for example `local-openai/gpt-4o`.

Resolution follows this order:

1. Configured alias, when available.
2. Exact catalog name.
3. Raw provider model name, only when it identifies exactly one catalog entry.

The routing service supports aliases internally, but V1 does not yet load aliases from durable
storage. Clients should use qualified catalog names.

Client permissions are evaluated against the model UUID, not its displayed name. This keeps
authorization stable even when catalog names or upstream names change.

## Control plane

The Next.js control plane is a separate application. It authenticates people through OIDC and
writes validated administrative changes to PostgreSQL. It does not call gateway-internal services
or share gateway implementation code.

Control-plane roles are:

- `admin`: the single global administrator; manages providers, models, clients, and assignments;
- `developer`: manages permissions and limits for assigned gateway clients;
- `viewer`: read-only access.

Gateway clients represent applications or teams. They are distinct from the individual people
who sign in to the control plane.

## Schema ownership

The gateway and control plane share the SQL migrations in
[`database/postgres/migrations`](../database/postgres/migrations). Neither application applies
migrations at startup. Deployments run the dedicated SQLx migration image and Helm Job before
updating either application.

## Availability behavior

- `/health` reports that the gateway process can respond.
- `/ready` requires initial configuration publication and a reachable Redis usage store.
- `/api/health` reports that the control-plane process can respond.
- `/api/ready` validates required authentication configuration and PostgreSQL connectivity.
- Both applications handle termination without accepting new work indefinitely; the gateway gives
  in-flight requests a bounded drain period.
