# RFC 2026-08-08-gateway-configuration-management — Gateway Configuration Management

- **Start Date:** 2026-08-08
- **Author(s):** TBD
- **Status:** Draft
- **Tracking Issue / PR:** TBD

---

## 1. Executive Summary

llm-mesh needs dynamic, gateway-wide configuration for provider connections, model routing, client identities, and future policy. V1 introduces a minimal control-plane API backed by PostgreSQL: the control plane validates and versions configuration changes, while data-plane gateways serve requests from an atomically replaced, validated in-memory `GatewayConfiguration` snapshot.

PostgreSQL is the durable system of record for gateway management. Redis is the data plane's shared low-latency store for short-lived and operational state; it is not a configuration authority.

## 2. Motivation and Goals

Gateway-wide settings cannot be supplied by each caller because the gateway, rather than an SDK, enforces them consistently. Rebuilding, redeploying, or restarting gateways for an alias change, a key rotation, or a new caller is operationally unacceptable; V1 therefore needs durable configuration management and runtime updates from the beginning.

- **Goals:**
  - Make PostgreSQL the authoritative store for managed gateway configuration in V1.
  - Provide a minimal V1 control-plane API under `/admin/v1/*` for validated configuration changes.
  - Apply a complete validated configuration version to running gateways without rebuilding, redeploying, or restarting them.
  - Keep data-plane request handling independent of PostgreSQL availability and database queries.
  - Separate bootstrap/machine settings from managed operational configuration.
  - Ship a reference deployment path that includes the supported PostgreSQL and configuration-delivery setup.
- **Non-Goals:**
  - Building a control-plane UI in V1.
  - Choosing whether operators use a UI, llm-mesh SDK, CLI, or direct HTTP client for `/admin/v1/*`.
  - Defining the complete authentication, authorization, policy, or secret-manager design.
  - Selecting a cloud, orchestration platform, or secret-management vendor.

## 3. Proposed Design

### V1 planes and lifecycle

V1 contains both a data plane and a minimal control plane. They have separate route namespaces and responsibilities:

```text
Administrator or automation
        |
        | /admin/v1/* configuration command
        v
Control plane
  validate → write versioned configuration → PostgreSQL
                                              |
                                              | publish configuration-version update
                                              v
Data-plane gateway configuration worker
  fetch complete version → validate → build immutable snapshot → atomically swap
                                                               |
                                                               v
Data-plane request handlers: /v1/*
  read only the current in-memory snapshot
```

- **Control plane (`/admin/v1/*`)** accepts administrative configuration changes, validates them, persists a new version in PostgreSQL, and records audit information. It is not used on the caller request path.
- **Data plane (`/v1/*`)** handles LLM requests. It never queries PostgreSQL to authenticate or route an individual request.
- **PostgreSQL** is the authoritative, durable configuration store.
- **Gateway configuration worker** receives configuration-version updates, obtains the complete candidate version, validates it, and atomically replaces the active snapshot only when it is valid.

New requests use the new snapshot after a successful swap. Requests already in flight continue with the snapshot they began with. If a candidate cannot be fetched or validated, the gateway retains the last known-good snapshot.

### PostgreSQL and Redis responsibilities

llm-mesh uses each datastore for the workload it is designed to serve:

```text
Control plane / gateway management
  PostgreSQL
    ├─ versioned gateway configuration
    ├─ client identities and credential verifiers or public keys
    ├─ model aliases and provider routing settings
    ├─ configuration audit records
    ├─ durable per-client token usage and cost records
    ├─ request/audit correlation records
    └─ future durable policy and budget definitions

Data plane / request processing
  Redis
    ├─ distributed rate-limit counters
    ├─ future budget consumption and reservations
    ├─ request-signing replay protection / nonce state
    ├─ cache entries
    └─ other short-lived coordination state
```

PostgreSQL is authoritative for managed configuration. Redis must not be used as the source of truth for configuration, identities, aliases, or policy definitions. Conversely, data-plane handlers should not depend on a PostgreSQL query for normal request processing; they use the active in-memory configuration snapshot and Redis only when a feature requires shared operational state.

The control plane also persists client-level usage and cost for observability, reporting, audit, and future budget reconciliation. A durable usage record includes the client identity, request time and outcome, selected provider and concrete model, input/output token usage, calculated cost, and a request or audit correlation identifier. The data plane may deliver these records asynchronously so reporting storage does not delay a caller response; its delivery, retry, and loss-handling guarantees require a dedicated observability and usage-accounting design.

### PostgreSQL configuration model

PostgreSQL stores versioned configuration by domain. The exact table design will evolve with feature RFCs, but V1 must support a complete, consistent configuration version rather than applying unrelated rows independently.

```text
ConfigurationVersion
  ├─ version identifier
  ├─ creation time and actor
  ├─ validation status
  └─ domains
       ├─ provider definitions and credential references
       ├─ model aliases and routing settings
       ├─ client identities and credential verifiers/public keys
       └─ future budgets and policy settings
```

The control plane creates a new version transactionally. A gateway loads that complete version into the internal model:

```rust
struct GatewayConfiguration {
    version: ConfigurationVersion,
    providers: ProviderConfiguration,
    routing: RoutingConfiguration,
    authentication: AuthenticationConfiguration,
}
```

The internal model is independent of PostgreSQL table shape. It is the only configuration representation consumed by data-plane services.

### Runtime update delivery

Configuration changes must not require a gateway restart. V1 gateways maintain an immutable in-memory snapshot and use an asynchronous update path to refresh it.

PostgreSQL notification can signal that a new version exists; periodic reconciliation provides a recovery path if a notification is missed. These mechanisms are for configuration refresh only, never for individual data-plane requests.

```text
PostgreSQL version N+1 committed
        |
        +-- notification wakes gateways promptly
        |
        +-- periodic reconciliation detects missed updates
                    |
                    v
      gateway loads and validates version N+1
                    |
          valid ────┴──── invalid/unavailable
            |                    |
            v                    v
  atomic active-snapshot    keep active snapshot N
       swap to N+1
```

The final notification and reconciliation implementation is an implementation detail, but it must preserve the last known-good configuration and make the active configuration version observable.

### Bootstrap configuration and secrets

Files remain necessary only for bootstrap settings: how this gateway process listens, reaches PostgreSQL, and receives its deployment identity and secret references. They are not the source of aliases, caller records, policies, or provider routing settings.

The standard bootstrap location is:

```text
/opt/llm-mesh/configs/bootstrap.yaml
```

Illustrative bootstrap configuration:

```yaml
listen:
  host: 0.0.0.0
  port: 8080

postgres:
  connection_reference: llm-mesh-postgres

gateway_identity:
  credential_reference: llm-mesh-gateway-identity
```

Plaintext provider credentials and private client keys are never stored in the configuration database or bootstrap file. PostgreSQL records may contain a secret reference, public key, or one-way credential verifier. The deployment environment supplies the secret material through the operator's chosen secret-management system.

### Service interfaces and source ownership

Data-plane services depend on narrow domain interfaces, never on YAML, a configuration file, or a PostgreSQL client. The configuration worker is the only data-plane component that obtains managed configuration from PostgreSQL.

```text
Gateway service
        |
        +-- ClientIdentityProvider        → identities and credential verifiers
        +-- ModelRoutingProvider          → aliases and routing settings
        +-- ProviderConfigurationProvider → provider definitions and credential references
        +-- future BudgetPolicyProvider   → budgets and policy settings
                |
                v
          current validated in-memory snapshot
```

For example, authentication relies on client identity data through an interface; it does not know whether the current snapshot originated in PostgreSQL or how it was delivered:

```rust
trait ClientIdentityProvider {
    fn current_identities(&self) -> ClientIdentitySnapshot;
}

struct AuthenticationService<P: ClientIdentityProvider> {
    identity_provider: P,
}
```

This separation applies to every managed domain. It permits control-plane storage and delivery to evolve without changing data-plane request handling or caller-facing API formats.

### Reference deployments

llm-mesh will ship a supported reference deployment path. That path must include PostgreSQL provisioning or connection configuration, bootstrap-file delivery, secret references, database migrations, and the control-plane-to-gateway configuration-update path. Operators using the reference Helm chart, Compose setup, or a future equivalent should not need to invent configuration delivery themselves.

Other deployment methods remain possible, provided they supply the same bootstrap inputs and meet the same PostgreSQL, migration, secret, and update-delivery requirements.

## 4. Drawbacks and Risks

- PostgreSQL and the control plane are V1 operational dependencies, increasing deployment and maintenance work compared with a static file.
- The control plane requires strong administrator authentication, authorization, audit logging, and careful API design; these are security-critical.
- A faulty update pipeline could distribute invalid or unwanted configuration broadly. Versioning, validation, audit records, and rollback are required safeguards.
- Gateways can temporarily serve a stale last-known-good snapshot while disconnected from PostgreSQL; the maximum acceptable staleness must be defined per configuration domain.
- Reference deployment artifacts must be maintained alongside the gateway and database schema.

## 5. Rationale and Alternatives

PostgreSQL plus a control-plane API makes frequent configuration changes durable, auditable, and dynamically applicable without tying them to an image or deployment lifecycle. In-memory snapshots preserve predictable data-plane latency and availability.

- **File-backed configuration with restart or rolling restart.** Rejected because routine changes such as client-key rotation, caller onboarding, and alias updates must not require gateway restarts or deployment rollouts.
- **File watching and live YAML reload.** Rejected because it still leaves configuration management, versioning, validation, audit, and fleet consistency as deployment-specific problems.
- **Query PostgreSQL on every request.** Rejected because it adds request latency and couples data-plane availability to the database.
- **Control plane only in a later release.** Rejected because delaying it would require a disruptive replacement of V1 configuration management once dynamic updates become necessary.
- **Operator-defined deployment without a reference path.** Rejected because users of our supported deployment path should receive a complete configuration-delivery design, not an architectural gap to solve themselves.

## 6. Compatibility and Migration

This RFC introduces `/admin/v1/*` as a V1 control-plane namespace and does not change caller-facing `/v1/*` request formats. Gateway deployments require PostgreSQL, database migrations, and bootstrap configuration at `/opt/llm-mesh/configs/bootstrap.yaml` before they can start.

Each configuration update creates a new version. Gateways keep serving the prior valid version until the new version has been fetched and validated, then switch atomically. If a new version causes an operational problem, the control plane can publish or restore a prior known-good version; gateways apply it through the same update path without restart.

Any earlier file-backed prototype configuration must be migrated into versioned PostgreSQL records before the corresponding gateway feature is enabled. The bootstrap file remains intentionally small and is not a fallback source for managed operational configuration.

## 7. Unresolved Questions

- Which initial `/admin/v1/*` resources and commands are required for V1, and which configuration domains can remain deferred?
- How do administrators and automation call the control plane in V1: UI, SDK, CLI, direct HTTP, or a combination?
- What administrator authentication and authorization model protects `/admin/v1/*`?
- How are configuration versions approved, rolled back, and audited?
- Should V1 use PostgreSQL `LISTEN`/`NOTIFY`, polling, or both for configuration-version delivery?
- What staleness and propagation targets apply to alias changes, credential revocation, and future policy changes?
- What reference deployment artifact should ship first: Compose, Helm, or both?
- Which secret-reference format should the gateway support without coupling to a specific secret manager?
