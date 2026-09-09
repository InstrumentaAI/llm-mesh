# RFC 0005: In-Memory Data Path for Extreme Scale

- **Start Date:** 2026-08-20
- **Author(s):** TBD
- **Status:** Draft, exploratory
- **Tracking Issue / PR:** TBD

---

## 1. Executive Summary

This RFC explores an in-memory data-path architecture in which normal inference requests do not synchronously access PostgreSQL, Redis, or another shared database. Each gateway replica serves requests from a validated, immutable configuration snapshot; background workers asynchronously refresh configuration, replenish local resource leases, and export usage and audit events.

The aim is predictable low latency and horizontal scaling toward a fleet capacity of millions of requests per second. This document proposes architectural boundaries for review, not final performance claims or complete designs for every coordinated feature.

## 2. Motivation and Goals

A mandatory database operation per request adds network latency, increases tail-latency variance, and makes a shared service part of the gateway's availability and scaling envelope. At extreme scale, database traffic would grow directly with inference traffic.

llm-mesh should perform the common request path using bounded local computation. Shared systems remain necessary for durable configuration, global coordination, and reporting, but their use should be amortized or asynchronous unless an operator explicitly chooses strict consistency.

### Goals

- Keep normal inference independent of synchronous database access.
- Scale request capacity horizontally by adding gateway replicas.
- Serve authentication, routing, contracts, and policy from immutable in-memory state.
- Apply configuration changes asynchronously without restarting gateways.
- Preserve the last-known-good configuration during control-plane failure.
- Move usage, audit, and telemetry delivery off the synchronous request path.
- Explore local leases for globally bounded features such as spend budgets.
- Define bounded behavior during dependency failure and overload.
- Establish measurable latency, throughput, concurrency, and scaling objectives.

### Non-goals

- Claiming that strict global enforcement is possible without coordination.
- Defining the final storage, notification, or deployment technology.
- Guaranteeing an RPS number before repeatable benchmarks exist.
- Optimizing provider inference latency.
- Removing PostgreSQL or Redis from the overall architecture.
- Fully designing multi-region consistency.

## 3. Proposed Direction

### Architectural invariant

The proposed default invariant is:

> A normal inference request must not require a synchronous call to PostgreSQL, Redis, or another shared database to authenticate, resolve a route, evaluate a portable model contract, or select an upstream target.

Features configured for strict global consistency may be explicit exceptions. Those exceptions must document their latency, availability, and scaling trade-offs rather than becoming hidden dependencies of every request.

### Request path

```text
Client request
      |
      v
HTTP parsing and validation
      |
      v
Load current immutable snapshot
      |
      +-- authenticate client
      +-- resolve direct model, alias, or portable contract
      +-- evaluate local policy and admission control
      +-- reserve locally leased budget, when enabled
      +-- select and prepare upstream request
      |
      v
Provider or self-hosted inference endpoint
```

All normal decisions use prevalidated and, where useful, precompiled in-memory structures. Request handlers never observe partially loaded configuration.

### Immutable configuration snapshots

Each replica holds one active `GatewayConfiguration` snapshot containing data-path configuration, including:

- client identities and credential-verification material;
- providers, deployments, models, and credential references;
- aliases, routes, and fallback policy;
- portable model contracts and target capability metadata;
- locally enforceable policy and resource definitions.

A background worker performs the update lifecycle:

```text
Observe desired version N+1
        |
Fetch the complete candidate version
        |
Validate and compile data-path structures
        |
     valid? ---------------- no --> record rejection; retain version N
        |
       yes
        |
Atomically replace active snapshot N with N+1
```

New requests use the new snapshot. In-flight requests retain the snapshot with which they began. Old snapshots are reclaimed after their final reference is released.

Notifications may prompt a fast refresh, while periodic reconciliation recovers missed notifications. Neither mechanism is used by individual requests.

### Authentication and policy

Credential verifiers, public keys, authorization assignments, and compiled policy required by request handlers are part of the snapshot or another atomically replaceable local structure. Revocation is asynchronous, so security-sensitive configuration requires explicit propagation objectives and monitoring.

The design must distinguish data safe to hold in a snapshot from secret material that should remain in a deployment-provided secret store or local secret agent. A request must not query the control-plane database to authenticate a caller.

### Global budgets through local leases

Strict global spend accounting normally requires a serialized shared update. This RFC explores amortizing that coordination through local leases.

A central allocator atomically grants part of a budget to a replica. The replica reserves estimated request cost from that allocation in memory. A background worker requests more allocation before exhaustion and reports actual consumption asynchronously.

```text
Global budget allocator
        |
        | occasional atomic lease grant
        v
Replica-local budget allocation
        |
        | frequent in-memory reservations
        v
Individual requests
```

Allocation is demand-based rather than a fixed percentage per replica. The total centrally granted amount must not exceed the unallocated global budget.

The request lifecycle is:

1. Estimate and reserve the maximum permitted request cost locally.
2. Dispatch only when the reservation succeeds.
3. Reconcile the reservation with actual provider usage.
4. Return unused reservation to the local allocation.
5. Export consumption asynchronously.

Local atomic counters and a single-flight refill signal keep Redis access out of the common path. Refills start before exhaustion. At zero, a request may be rejected immediately or wait for an already-running refill for a short, bounded period.

Leasing provides bounded rather than exact real-time enforcement. Exposure includes outstanding leases, in-flight reservations, and estimation error. Lease size, duration, expiry, fencing, crash recovery, and behavior near exhaustion require a dedicated design.

Operators requiring strict zero-overspend reservation may choose synchronous centralized enforcement. That mode is an explicit exception and adds network latency and a shared availability dependency.

### Readiness and dependency failure

Project or client budget exhaustion does not make a replica unready. Readiness represents whether the replica can safely serve gateway traffic, not whether a particular caller may spend.

| Condition | Data-plane behavior |
|---|---|
| PostgreSQL unavailable | Continue from the last-known-good snapshot; configuration changes pause |
| Configuration notification unavailable | Continue serving; periodic reconciliation recovers updates |
| Budget allocator unavailable with lease remaining | Continue locally budgeted requests |
| Budget allocator unavailable with lease exhausted | Reject affected budget-controlled requests according to policy |
| Telemetry or usage sink unavailable | Buffer within a fixed bound, then sample, drop, or fail according to policy |
| Invalid configuration version | Retain active snapshot and expose the rejected version and reason |

The gateway must not accumulate unbounded queues while a dependency is unavailable.

### Asynchronous events

Usage, audit, and telemetry events are written to bounded local queues and drained by background workers in batches. Enqueuing must have a known upper bound and avoid high-cardinality synchronous work.

Every event class requires an overload policy, such as:

- lossless within a bounded durable buffer;
- sampled after a threshold;
- dropped with an explicit counter;
- fail closed when guaranteed audit delivery is required.

Best-effort delivery must not be described as durable accounting.

### Admission control and overload

Each replica should use local signals such as active requests, concurrent streams, queued work, memory pressure, and upstream capacity to reject work before resource exhaustion.

All queues, stream buffers, request bodies, translated payloads, and telemetry buffers require explicit limits. Overload responses should be fast and stable, and replicas should recover without restart after load subsides.

### Performance objectives

The exploratory fast-path objective is approximately 100 microseconds of median gateway-added latency for a small request under controlled conditions. This is not a current performance claim.

A benchmark profile must state:

- request and response size;
- direct, alias, or contract routing mode;
- authentication and budget mode;
- streaming behavior;
- connection and TLS reuse;
- concurrency and replica count;
- mock-provider behavior;
- telemetry configuration;
- hardware and network topology.

Separate measurements are required for:

- decision-engine latency;
- application processing from request body to prepared upstream body;
- full proxy overhead against a local mock provider;
- stream establishment and concurrent streams;
- RPS and bandwidth per core and replica;
- p50, p95, and p99 gateway-added latency;
- memory per active stream;
- scaling efficiency as replicas are added;
- behavior during configuration swaps, dependency outages, and overload.

The long-term fleet objective is 1–10 million requests per second. Any such result must include its complete workload definition and must not be presented as a single-instance or provider-inclusive claim.

## 4. Drawbacks and Risks

- Replicas may temporarily serve different configuration versions.
- Security revocations and policy changes are not instantaneous.
- Local leases permit bounded budget exposure and may strand allocation on failed replicas.
- In-memory state increases per-replica memory and compilation work.
- Background pipelines add operational states requiring strong observability.
- Bounded queues force choices between dropping data, degrading features, and rejecting requests.
- A 100-microsecond median objective may conflict with complex translation, cryptography, telemetry, or large payloads.
- Synthetic pass-through throughput may distort priorities unless correctness and streaming workloads are benchmarked too.

## 5. Rationale and Alternatives

### Synchronous PostgreSQL lookup per request

Rejected as the default because it ties request latency and availability to the control-plane database and scales database traffic with inference traffic.

### Synchronous Redis operation per request

Useful when strict coordination is mandatory, but rejected as the universal default. A network round trip is likely to dominate the latency objective and introduces hot-key, sharding, and failover concerns.

### Replica-local configuration files

They provide fast reads but do not solve fleet-wide versioning, validation, auditability, or live updates. Validated snapshots retain local-read performance with managed asynchronous updates.

### Fixed budget share per replica

Rejected because replica count and traffic distribution change dynamically. Demand-based leases do not require every replica to know current fleet membership.

### Post-facto usage without reservation

This offers the fastest path but cannot prevent overspend. It may remain an observe-only mode, not enforced budgeting.

## 6. Compatibility and Migration

This direction does not change the caller-facing `/v1/*` API. It changes how gateways obtain and consume operational configuration and coordinated resources.

Features should migrate incrementally to snapshot-backed interfaces. Each feature must document whether it is local, leased, strictly coordinated, or observe-only. A feature must not silently introduce a synchronous shared dependency into the normal path.

If a snapshot or asynchronous subsystem proves unsafe, the gateway retains its previous valid snapshot and disables the affected feature according to its failure policy. Configuration rollback uses the same versioned publication path as forward updates.

## 7. Questions for Review

- Is no synchronous database access an invariant or a strong default with documented exceptions?
- Which configuration domains require tighter propagation guarantees?
- What stale duration is acceptable for credential revocation, routing, and policy?
- Which global features need strict coordination, and which can use leases or approximation?
- What overspend bound is acceptable for leased budgets?
- Should budget exhaustion briefly wait for refill or reject immediately?
- What belongs in the immutable snapshot versus separate local stores?
- Should configuration be one snapshot or independently updated domains?
- Which event classes must be durable, and what happens when their sinks fail?
- What workload defines the initial 100-microsecond objective?
- Which results are required before publishing a 1–10 million fleet RPS target?
- How should multi-region gateways coordinate configuration and budgets without cross-region request-path calls?
