# PostgreSQL and Redis Storage Model

- **Start Date:** 2026-09-09
- **Author(s):** TBD
- **Status:** Draft
- **Tracking Issue / PR:** TBD

---

## 1. Executive Summary

This RFC defines what llm-mesh stores in PostgreSQL and Redis. PostgreSQL is the durable source of truth for gateway configuration, callers, usage, and audit records; Redis contains expiring data-plane state such as counters, reservations, replay protection, response cache entries, and asynchronous usage events.

Managed records use UUID primary keys and represent the current configuration. This RFC does not introduce configuration-version identifiers or immutable configuration copies. A monotonic change revision may be used only as a reload signal and is not a configuration identity.

## 2. Motivation and Goals

[Architecture Principles](./2026-08-01-architecture-principles.md) establishes that the gateway enforces authentication, routing, budgets, rate limits, caching, policy, audit, and provider-key custody. [Gateway Configuration Management](./2026-08-08-gateway-configuration-management.md) assigns durable managed state to PostgreSQL, short-lived operational state to Redis, and requires data-plane requests to use an in-memory snapshot instead of querying PostgreSQL.

Those RFCs establish storage responsibilities but do not define the concrete entities, fields, relationships, or Redis key layout. A shared storage model is needed before migrations, repositories, control-plane APIs, and data-plane state operations are implemented.

- **Goals:**
  - Define the initial PostgreSQL tables and their ownership relationships.
  - Define the operational state stored in Redis and its expiration behavior.
  - Use UUIDs for durable entity identity without configuration version IDs.
  - Keep models and their current pricing in one table.
  - Keep each client and its API-key hash in one table.
  - Support typed, multi-valued client tags.
  - Preserve PostgreSQL as the durable authority and keep it off the per-request data-plane path.
  - Avoid storing plaintext credentials, prompts, or generated content.
- **Non-Goals:**
  - Define control-plane HTTP request and response formats.
  - Select a secret manager or durable message broker.
  - Define provider-specific request payloads.
  - Support multi-tenancy, which remains out of scope for V1 under the Architecture Principles RFC.
  - Define table partition schedules or final retention periods.

## 3. Proposed Design

### 3.1 Storage boundaries

```text
PostgreSQL: durable authority                 Redis: expiring operational state
--------------------------------             ---------------------------------
managed operational settings                 rate-limit counters
providers and models                         budget consumption and reservations
aliases                                      replay-protection nonces
clients, credentials, and tags               response cache entries
permission and limit definitions             idempotency records
durable request usage and attempts            configuration reload signals
administrative audit events                  pending usage events
```

The control plane writes managed configuration to PostgreSQL in a transaction. A configuration worker reloads the complete managed configuration, validates it, builds an immutable runtime snapshot, and atomically replaces the active snapshot. In-flight requests retain the snapshot with which they started.

Redis is not an authority for providers, models, aliases, clients, credentials, permissions, or policy definitions. Loss of Redis may lose cache entries and transient coordination state, but must not erase managed configuration.

#### PostgreSQL table inventory

| Table name | Purpose |
|---|---|
| `providers` | Configured upstream provider connections and secret references |
| `models` | Provider models, capabilities, limits, and current pricing |
| `model_aliases` | Caller-facing aliases mapped to concrete models |
| `clients` | Caller identity, client type, status, and API-key hash |
| `client_tags` | Typed, multi-valued tags assigned to clients |
| `client_model_permissions` | Per-client allow or deny rules for concrete models |
| `rate_limit_policies` | Durable rate-limit definitions |
| `budget_policies` | Durable monetary budget definitions |
| `inference_requests` | Durable request-level usage, cost, and outcome records |
| `provider_attempts` | Retry and fallback attempt records for each request |
| `audit_events` | Administrative and security-relevant change history |

#### Redis structure inventory

Redis has no relational tables. The equivalent named storage structures are key patterns and a stream:

| Key pattern or stream name | Redis type | Purpose |
|---|---|---|
| `llm-mesh:rate-limit:{policy_uuid}:{window_id}` | String counter | Consumption for one rate-limit policy and time window |
| `llm-mesh:budget:{policy_uuid}:{period}` | Hash | Current budget consumption and reservations |
| `llm-mesh:reservation:{request_uuid}` | Hash | Per-request budget reservation |
| `llm-mesh:nonce:{client_uuid}:{nonce_hash}` | String | Replay protection |
| `llm-mesh:cache:{request_hash}` | String or binary value | Cached provider response |
| `llm-mesh:idempotency:{client_uuid}:{idempotency_key}` | String or binary value | Idempotent request result |
| `llm-mesh:configuration:revision` | String counter | Configuration reload signal |
| `llm-mesh:usage-events` | Stream | Pending durable usage writes |

### 3.2 Common PostgreSQL conventions

- Durable entities use UUID primary keys. Association tables use their natural composite identity where no independent lifecycle is required.
- Timestamps use `TIMESTAMPTZ` and are stored in UTC.
- Monetary values use `NUMERIC`, never floating-point types.
- Extensible provider-specific settings may use `JSONB`; fields required for identity, constraints, joins, or enforcement remain typed columns.
- Status and type fields are constrained to supported values, either with PostgreSQL enums or check constraints.
- Foreign-key columns used in request processing or administration are indexed.

### 3.3 Providers — `providers`

A provider row represents one configured connection. Multiple connections may use the same provider type, for example separate OpenAI accounts or separate Bedrock regions.

```text
providers
  id                    UUID PRIMARY KEY
  name                  TEXT NOT NULL UNIQUE
  provider_type         TEXT NOT NULL
  base_url              TEXT NULL
  credential_reference  TEXT NOT NULL
  region                TEXT NULL
  enabled               BOOLEAN NOT NULL DEFAULT TRUE
  timeout_ms            INTEGER NULL
  max_retries           INTEGER NOT NULL DEFAULT 0
  settings              JSONB NOT NULL DEFAULT '{}'
  created_at            TIMESTAMPTZ NOT NULL
  updated_at            TIMESTAMPTZ NOT NULL
```

`credential_reference` points to secret material supplied by the deployment environment. Provider credentials are never stored in PostgreSQL or Redis.

### 3.4 Models and pricing — `models`

Models and their current prices are stored together because pricing is an attribute used to route and account for the configured model. Prices are mutable configuration, not constants compiled into the gateway. V1 does not maintain a separate price-history table.

```text
models
  id                     UUID PRIMARY KEY
  provider_id            UUID NOT NULL REFERENCES providers(id)
  name                   TEXT NOT NULL
  display_name           TEXT NULL
  model_type             TEXT NOT NULL
  enabled                BOOLEAN NOT NULL DEFAULT TRUE
  supports_streaming     BOOLEAN NOT NULL DEFAULT FALSE
  supports_tools         BOOLEAN NOT NULL DEFAULT FALSE
  supports_vision        BOOLEAN NOT NULL DEFAULT FALSE
  context_window_tokens  INTEGER NULL
  max_output_tokens      INTEGER NULL
  input_token_price      NUMERIC NULL
  cache_read_input_token_price NUMERIC NULL
  cache_write_input_token_price NUMERIC NULL
  output_token_price     NUMERIC NULL
  price_per_tokens       INTEGER NOT NULL DEFAULT 1000000
  currency               CHAR(3) NOT NULL
  settings               JSONB NOT NULL DEFAULT '{}'
  created_at             TIMESTAMPTZ NOT NULL
  updated_at             TIMESTAMPTZ NOT NULL

  UNIQUE (provider_id, name)
```

`cache_read_input_token_price` applies only to input tokens that the provider reports as served from its prompt cache. `cache_write_input_token_price` applies only to input tokens that the provider reports as written to its prompt cache. If the provider does not report cache usage, all reported input tokens use `input_token_price`.

A null price means that the rate is unknown or unsupported; it is different from a zero price. A model with unknown required pricing cannot participate in hard monetary-budget enforcement unless an explicit policy permits unknown cost.

Prices may be changed through the control plane at any time. Each provider attempt captures the rates it actually used, so updating the current prices on `models` does not change historical usage or reports.

### 3.5 Model aliases — `model_aliases`

[Model Routing and Aliasing](./2026-08-01-model-routing-and-aliasing.md) defines aliases as global caller-facing names that resolve to one concrete provider model. Request-level fallback remains part of the inference request and is not stored in an alias.

```text
model_aliases
  id          UUID PRIMARY KEY
  alias       TEXT NOT NULL UNIQUE
  model_id    UUID NOT NULL REFERENCES models(id)
  description TEXT NULL
  enabled     BOOLEAN NOT NULL DEFAULT TRUE
  created_at  TIMESTAMPTZ NOT NULL
  updated_at  TIMESTAMPTZ NOT NULL
```

### 3.6 Clients and API keys — `clients`

A client is a caller application or service. Client identity and its single active API-key hash are stored in the same row for V1.

```text
clients
  id                          UUID PRIMARY KEY
  name                        TEXT NOT NULL UNIQUE
  display_name                TEXT NULL
  client_type                 TEXT NOT NULL
  status                      TEXT NOT NULL
  client_api_key_hash         BYTEA NOT NULL UNIQUE
  expires_at                  TIMESTAMPTZ NULL
  revoked_at                  TIMESTAMPTZ NULL
  last_used_at                TIMESTAMPTZ NULL
  metadata                    JSONB NOT NULL DEFAULT '{}'
  created_at                  TIMESTAMPTZ NOT NULL
  updated_at                  TIMESTAMPTZ NOT NULL
```

`client_type` distinguishes caller categories used by administration and policy, initially `service`, `user`, and `automation`. The allowed set can expand through a migration when another semantic type is required.

The gateway generates an opaque, high-entropy API key and returns it only when the client is created. PostgreSQL stores only its one-way hash; the plaintext API key cannot be recovered later. The hashing algorithm is fixed by the application and is not repeated in every row.

The authentication snapshot is an in-memory map from API-key hash to the compact client authentication record. For each request, the gateway hashes the presented key and performs an in-memory lookup; it does not query PostgreSQL. One `clients` row supports one active API key. Supporting overlapping keys for zero-downtime rotation would require revisiting this choice.

### 3.7 Client tags — `client_tags`

Tags are normalized because a client may have multiple tags, tag types need to be queryable, and policies may later select clients by a typed tag.

```text
client_tags
  client_id   UUID NOT NULL REFERENCES clients(id) ON DELETE CASCADE
  tag_type    TEXT NOT NULL
  value       TEXT NOT NULL
  created_at  TIMESTAMPTZ NOT NULL

  PRIMARY KEY (client_id, tag_type, value)
```

Examples include `environment=production`, `team=payments`, and `cost_center=cc-1042`. A client may have more than one value for a tag type unless a control-plane validation rule declares that type single-valued.

### 3.8 Permissions and limits

This domain uses the PostgreSQL tables `client_model_permissions`, `rate_limit_policies`, and `budget_policies`.

Policy definitions remain durable in PostgreSQL; only their current counters belong in Redis.

```text
client_model_permissions
  client_id   UUID NOT NULL REFERENCES clients(id) ON DELETE CASCADE
  model_id    UUID NOT NULL REFERENCES models(id) ON DELETE CASCADE
  effect      TEXT NOT NULL
  created_at  TIMESTAMPTZ NOT NULL
  updated_at  TIMESTAMPTZ NOT NULL

  PRIMARY KEY (client_id, model_id)
```

Authorization is evaluated against the concrete `model_id` after resolving the caller's model name or alias. Permissions are never attached to an alias. If an alias is repointed, clients without explicit permission for the new target model are denied rather than silently gaining access to a more capable or expensive model.

```text
rate_limit_policies
  id              UUID PRIMARY KEY
  client_id       UUID NULL REFERENCES clients(id)
  metric          TEXT NOT NULL
  limit_value     BIGINT NOT NULL
  window_seconds  INTEGER NOT NULL
  enabled         BOOLEAN NOT NULL DEFAULT TRUE
  created_at      TIMESTAMPTZ NOT NULL
  updated_at      TIMESTAMPTZ NOT NULL
```

```text
budget_policies
  id            UUID PRIMARY KEY
  client_id     UUID NULL REFERENCES clients(id)
  limit_amount  NUMERIC NOT NULL
  currency      CHAR(3) NOT NULL
  period        TEXT NOT NULL
  timezone      TEXT NOT NULL
  enforcement   TEXT NOT NULL
  enabled       BOOLEAN NOT NULL DEFAULT TRUE
  created_at    TIMESTAMPTZ NOT NULL
  updated_at    TIMESTAMPTZ NOT NULL
```

A null `client_id` means the policy applies globally. Tag-targeted policy rules are deferred until their precedence relative to direct client policies is defined.

### 3.9 Durable usage — `inference_requests` and `provider_attempts`

One caller request can produce several upstream attempts due to retries and fallback. Request-level and attempt-level facts are stored separately.

```text
inference_requests
  id                   UUID PRIMARY KEY
  client_id            UUID NOT NULL REFERENCES clients(id)
  requested_model      TEXT NOT NULL
  resolved_alias_id    UUID NULL REFERENCES model_aliases(id)
  selected_model_id    UUID NULL REFERENCES models(id)
  endpoint             TEXT NOT NULL
  streaming            BOOLEAN NOT NULL
  started_at           TIMESTAMPTZ NOT NULL
  completed_at         TIMESTAMPTZ NULL
  status               TEXT NOT NULL
  http_status          INTEGER NULL
  input_tokens         BIGINT NOT NULL DEFAULT 0
  cached_input_tokens  BIGINT NOT NULL DEFAULT 0
  cache_write_input_tokens BIGINT NOT NULL DEFAULT 0
  output_tokens        BIGINT NOT NULL DEFAULT 0
  total_cost           NUMERIC NOT NULL DEFAULT 0
  currency             CHAR(3) NOT NULL
  error_code           TEXT NULL
  trace_id             TEXT NULL
```

```text
provider_attempts
  id                 UUID PRIMARY KEY
  request_id         UUID NOT NULL REFERENCES inference_requests(id)
  provider_id        UUID NOT NULL REFERENCES providers(id)
  model_id           UUID NOT NULL REFERENCES models(id)
  attempt_number     INTEGER NOT NULL
  attempt_type       TEXT NOT NULL
  started_at         TIMESTAMPTZ NOT NULL
  completed_at       TIMESTAMPTZ NULL
  status             TEXT NOT NULL
  provider_status    INTEGER NULL
  input_tokens       BIGINT NOT NULL DEFAULT 0
  cached_input_tokens BIGINT NOT NULL DEFAULT 0
  cache_write_input_tokens BIGINT NOT NULL DEFAULT 0
  output_tokens      BIGINT NOT NULL DEFAULT 0
  applied_input_token_price NUMERIC NULL
  applied_cache_read_input_token_price NUMERIC NULL
  applied_cache_write_input_token_price NUMERIC NULL
  applied_output_token_price NUMERIC NULL
  applied_price_per_tokens INTEGER NULL
  cost               NUMERIC NOT NULL DEFAULT 0
  currency           CHAR(3) NOT NULL
  error_code         TEXT NULL

  UNIQUE (request_id, attempt_number)
```

Within llm-mesh, `input_tokens` means total provider-reported input tokens. Cache-read and cache-write token counts are subsets of that total. The standard-priced input quantity is:

```text
standard_input_tokens =
  input_tokens - cached_input_tokens - cache_write_input_tokens
```

The attempt cost is calculated from the captured rates:

```text
cost =
  (standard_input_tokens * applied_input_token_price
   + cached_input_tokens * applied_cache_read_input_token_price
   + cache_write_input_tokens * applied_cache_write_input_token_price
   + output_tokens * applied_output_token_price)
  / applied_price_per_tokens
```

Provider adapters must normalize provider-specific usage fields into these categories. Merely requesting prompt caching does not qualify for cache pricing; the provider must report a cache read or cache write.

Prompts and generated responses are not stored in PostgreSQL. Usage records contain metadata needed for accounting and operational diagnosis, not caller content.

### 3.10 Administrative audit — `audit_events`

```text
audit_events
  id             UUID PRIMARY KEY
  actor_type     TEXT NOT NULL
  actor_id       UUID NULL
  action         TEXT NOT NULL
  resource_type  TEXT NOT NULL
  resource_id    UUID NULL
  occurred_at    TIMESTAMPTZ NOT NULL
  request_id     TEXT NULL
  old_value      JSONB NULL
  new_value      JSONB NULL
  metadata       JSONB NOT NULL DEFAULT '{}'
```

Audit payloads must redact API-key hashes, secret references where sensitive, and any other secret material.

### 3.11 Redis key model

V1 has one gateway deployment per Redis namespace. Keys use the `llm-mesh` application prefix and domain-specific UUIDs where isolation or atomic co-location is needed:

```text
llm-mesh:<domain>:<identifier...>
```

Braces around a client, policy, or request UUID provide a Redis Cluster hash tag for operations that need related keys in one slot.

#### Rate-limit counters

```text
llm-mesh:rate-limit:{client:<client_uuid>}:<policy_uuid>:<window_id>
llm-mesh:rate-limit:{global}:<policy_uuid>:<window_id>
```

Each value is an integer counter for the metric declared by its `rate_limit_policies` row, such as requests or tokens. The policy determines whether the counter is client-specific or global, its limit, and its window duration. Keying by policy UUID supports multiple policies for the same client and policies with different windows without collisions. All counters of one client share a hash tag, and all global counters share another, so each group is checked and incremented atomically; see [Rate Limiting](./2026-10-29-rate-limiting.md).

`window_id` identifies the current fixed window using an unambiguous UTC value derived from `window_seconds`. The key's TTL is the remaining policy window. Counter increment and expiry initialization must be atomic.

#### Budget consumption and reservations

```text
llm-mesh:budget:{policy_uuid}:{period}
```

The hash contains `consumed_amount`, `reserved_amount`, and `updated_at`.

```text
llm-mesh:reservation:{request_uuid}
```

The reservation contains `policy_id`, `client_id`, `reserved_amount`, and `created_at`. It has a TTL so an interrupted request cannot reserve budget forever. Reserving, committing actual cost, and releasing unused value require atomic Redis operations.

#### Replay protection

```text
llm-mesh:nonce:{client_uuid}:{nonce_hash}
```

The value is created with `SET NX EX`; an existing key means that nonce has already been accepted.

#### Response cache

```text
llm-mesh:cache:{request_hash}
```

The cached value contains the serialized response, concrete model UUID, token counts, creation time, and content type. The request hash includes every response-affecting field and the resolved model UUID. Every cache entry has a TTL.

#### Idempotency

```text
llm-mesh:idempotency:{client_uuid}:{idempotency_key}
```

The value identifies the inference request and may contain the completed response needed to replay the result. It expires after the documented idempotency window.

#### Configuration reload signal

```text
llm-mesh:configuration:revision
```

The value is a monotonic integer incremented after a successful PostgreSQL configuration transaction. It is only a change detector, not a configuration version or foreign key. Redis Pub/Sub may wake gateway workers promptly, while periodic comparison of this revision recovers from missed messages.

#### Usage delivery

```text
llm-mesh:usage-events
```

A Redis Stream may buffer completed request and provider-attempt events for asynchronous insertion into PostgreSQL. Each event carries a UUID event identifier so the writer can be idempotent. If usage loss during a complete Redis failure is unacceptable, a durable broker or local disk spool is required; Redis cannot silently be treated as equivalent to PostgreSQL durability.

## 4. Drawbacks and Risks

- Storing only current configuration removes built-in database rollback and historical configuration reconstruction. Audit events show changes but are not guaranteed to recreate an earlier complete state.
- Combining a client and API key supports only one active key per client, complicating overlapping-key rotation.
- Combining models and pricing does not retain a separate price-history timeline. Historical attempts remain reproducible because they store both the applied rates and the calculated cost.
- Flexible `JSONB` settings require strict application validation to prevent invalid provider configuration.
- Redis budget operations require carefully tested atomic scripts or transactions to avoid overspending under concurrency.
- Asynchronous usage delivery creates a choice between low request latency and strict loss guarantees.
- Usage and audit tables can grow rapidly and will require retention and partitioning policies.

## 5. Rationale and Alternatives

### Current rows instead of configuration versions

This proposal supersedes [Gateway Configuration Management](./2026-08-08-gateway-configuration-management.md) only where that proposal requires each configuration update to create and publish a complete configuration version. Current UUID-identified rows are simpler for the initial control plane. Gateway Configuration Management remains authoritative for PostgreSQL ownership, configuration validation, asynchronous reload, immutable in-memory snapshots, last-known-good behavior, bootstrap configuration, and keeping PostgreSQL off the per-request path.

### Model and pricing in one table

A separate pricing table could retain effective-dated price history, but it adds joins and lifecycle rules before price history is required. The model row holds editable prices used for new requests. Every provider attempt copies the applicable rates and stores its calculated cost, allowing prices and even future calculation logic to change without rewriting historical accounting.

### Client and API key in one table

A separate API-key table naturally supports multiple simultaneous keys and rotation history. V1 instead chooses one client row with one opaque API-key hash for a smaller authentication model. This decision must be revisited before zero-downtime overlapping-key rotation is promised.

### Normalized client tags

Storing tags as `JSONB` would simplify writes, but typed tag queries, uniqueness constraints, and future policy selection would become less explicit. A `client_tags` table preserves the required `tag_type` and `value` shape and supports multiple tags per client.

### Redis for operational state only

Making Redis authoritative for managed configuration would conflict with [Gateway Configuration Management](./2026-08-08-gateway-configuration-management.md) and make expiration, eviction, and failover risks part of configuration correctness. PostgreSQL remains authoritative; Redis state is bounded and reconstructable where practical.

## 6. Compatibility and Migration

This RFC introduces a schema for functionality that is not yet implemented, so there is no production data migration. Database migrations should create PostgreSQL tables in dependency order: providers, models, aliases, clients, tags and policies, then usage and audit tables.

Any prototype based on the configuration-version tables in [Gateway Configuration Management](./2026-08-08-gateway-configuration-management.md) should migrate only its active configuration into the UUID-identified current tables and then remove version foreign keys after application code no longer reads them.

The public `/v1/*` request formats defined by [Root Service and Future Control Plane](./2026-08-04-root-service-and-user-interface.md) do not change. Future `/admin/v1/*` APIs operate on UUID resources from this proposal.

A deployment rollback must roll back application code and compatible migrations together. Destructive column or table removal should occur only in a later cleanup migration after the previous application version is no longer deployed.

## 7. Unresolved Questions

1. What exact `client_type` values are required for V1 beyond `service`, `user`, and `automation`?
2. Which client tag types are freely created, and which are centrally defined or single-valued?
3. Is overlapping client-key rotation required in V1 despite storing one API-key hash on each client?
4. How quickly must API-key revocation propagate to every gateway replica?
5. Do model prices need additional rates for cached output, audio, images, or provider-specific billable units?
6. What precedence applies among global, client-specific, and future tag-selected policies?
7. What delivery guarantee is required for usage records: best effort, at least once, or effectively once?
8. What retention and partitioning policies apply to inference requests, attempts, and audit events?
9. Should raw model names be qualified by provider connection when two providers expose the same name?
