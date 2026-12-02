# RFC 2026-11-22-gateway-observability — Gateway Observability

- **Start Date:** 2026-11-22
- **Author(s):** TBD
- **Status:** Draft
- **Tracking Issue / PR:** TBD

---

## 1. Executive Summary

This RFC defines a vendor-neutral observability model for `llm-mesh-gateway`. The gateway will
produce stable metrics for HTTP traffic, provider calls, policy enforcement, fallback, streaming,
configuration, and shared stores, and expose them through a Prometheus/OpenMetrics endpoint.

Prometheus, the Datadog Agent, or another compatible collector can scrape the same endpoint. The
gateway will not contain vendor-specific monitoring logic. Structured logs, distributed traces,
and durable audit events remain related signals, but metrics are the first implementation focus.

This RFC defines the complete direction and phased implementation. Approval of the RFC does not
automatically place every phase in V1; the V1 boundary remains an explicit review decision.

## 2. Motivation and Goals

The gateway currently emits structured logs through `tracing` and exposes `/health` and `/ready`.
It does not expose counters, gauges, histograms, a metrics endpoint, or a telemetry exporter.
Operators therefore cannot answer basic production questions without reconstructing them from
logs:

- How many requests is the gateway serving, and which APIs are in use?
- What are the gateway and provider latency distributions?
- How often do authentication, permission, rate-limit, and quota checks reject requests?
- How often is fallback used, and how often are all attempts exhausted?
- How long does a streaming request take to produce its first event?
- Are configuration reloads or Redis operations failing?
- Is an incident caused by the gateway, a provider, or shared infrastructure?

The Rust-native gateway RFC requires vendor-neutral logs, metrics, traces, and audit events. This
RFC turns the metrics part of that requirement into a concrete contract and defines how it aligns
with the other signals.

### 2.1 Goals

- Define stable, vendor-neutral metric names and meanings.
- Expose metrics in Prometheus/OpenMetrics format.
- Allow Prometheus and Datadog to consume the same gateway output.
- Measure the complete request lifecycle, including streaming and fallback.
- Allow operators to filter request, latency, usage, and policy metrics by authenticated client.
- Provide enough data to separate gateway overhead from upstream provider latency.
- Keep metric recording local and non-blocking on the request path.
- Prevent unbounded metric cardinality.
- Ensure observability failures never fail data-plane requests.
- Make metrics testable without requiring a monitoring backend.
- Introduce the implementation in independent phases.

### 2.2 Non-goals

- Operating Prometheus, Datadog, Grafana, or an OpenTelemetry Collector for users.
- Sending telemetry directly to a vendor from the request path.
- Using metrics as a billing ledger or exact per-client usage record.
- Putting API keys, request IDs, prompts, responses, or error messages in labels.
- Replacing structured logs with metrics.
- Defining durable audit-event storage and delivery guarantees.
- Requiring distributed tracing in the first metrics implementation.
- Selecting the exact V1 implementation phase in this RFC.

## 3. Proposed Design

### 3.1 Signal boundaries

The gateway has four related but distinct observability signals:

| Signal | Purpose | Examples |
|---|---|---|
| Metrics | Aggregated health, traffic, latency, and outcomes | Request count, p95 provider latency, rate-limit rejections |
| Logs | Human-readable diagnostic events with request context | Provider error, configuration reload failure |
| Traces | One request's path through gateway components | Authentication, routing, Redis, provider attempt |
| Audit and usage events | Durable business and governance records | Client, selected model, token usage, final outcome |

Metrics are bounded aggregates. Because gateway clients represent a controlled set of teams,
services, automations, or directly authenticated users, selected request-level metrics include the
authenticated client as a bounded dimension. Exact usage reconciliation still belongs in durable
audit and usage events rather than scraped counters.

### 3.2 Architecture

```text
HTTP middleware ───────────────┐
Policy and routing services ───┤
Provider attempts ─────────────┼──> Gateway metric instruments
Streaming lifecycle ───────────┤              │
Configuration and stores ──────┘              ▼
                                      OpenTelemetry metrics SDK
                                                 │
                                                 ▼
                                      Prometheus/OpenMetrics registry
                                                 │
                                           GET /metrics
                                             /         \
                                  Prometheus scrape   Datadog Agent scrape
```

Metric recording updates in-process instruments only. It performs no network operation. A
collector pulls the encoded values from `/metrics`, so collector downtime does not affect request
handling.

[OpenTelemetry](https://opentelemetry.io/docs/languages/rust/) is the instrumentation API because
it keeps metric production independent from the backend and provides a path to traces later. The
Prometheus exporter is the initial output format. The gateway does not add a Datadog-specific SDK;
the [Datadog Agent](https://docs.datadoghq.com/integrations/openmetrics/) consumes the same
OpenMetrics endpoint.

### 3.3 Gateway integration

The gateway adds an `observability` module with a small metrics handle:

```text
llm-mesh-gateway/src/observability/
├── mod.rs
└── metrics.rs
```

Application startup constructs the metrics provider and registry once. The metrics handle owns the
instruments and exposes domain-specific recording methods rather than allowing arbitrary metric
names throughout the codebase.

Conceptually:

```rust
pub struct GatewayMetrics {
    // OpenTelemetry counters, histograms, and gauges.
}

impl GatewayMetrics {
    pub fn record_http_request(&self, labels: HttpMetricLabels, duration: Duration);
    pub fn record_provider_attempt(&self, labels: ProviderMetricLabels, duration: Duration);
    pub fn record_policy_rejection(&self, policy: PolicyKind, api: ApiKind);
}
```

The exact Rust structure is an implementation detail, but metric names and label meanings are part
of the operational contract. Keeping recording methods centralized prevents spelling differences,
accidental high-cardinality labels, and inconsistent outcome values.

When metrics are disabled, the handle becomes a no-op. Business services must not branch on the
selected telemetry backend.

### 3.4 Metrics endpoint

The gateway exposes:

```text
GET /metrics
```

The endpoint:

- Returns [Prometheus or OpenMetrics text](https://prometheus.io/docs/instrumenting/exposition_formats/)
  generated by the exporter.
- Returns the correct versioned `Content-Type`.
- Is not protected by client API-key authentication.
- Is excluded from request-volume and request-latency metrics to avoid self-observation loops.
- Is intended for internal infrastructure and must not be exposed through the public ingress.
- May include authenticated client UUIDs and configured client names, so it is treated as an
  internal operational endpoint.
- Does not include prompts, responses, credentials, or request identifiers.

The initial implementation can use the gateway's existing listener. A separate administrative
listener can be added later if deployments cannot reliably restrict the route at the ingress or
network-policy layer.

### 3.5 Naming and labels

All gateway-owned metrics use the `llm_mesh_` prefix. Names use Prometheus unit suffixes:

- Counters end in `_total`.
- Durations end in `_seconds`.
- Sizes end in `_bytes`.
- Timestamps end in `_timestamp_seconds`.

Labels must come from bounded enumerations or controlled configuration. Allowed label dimensions
include:

- `api`: `chat_completions`, `responses`, `embeddings`, `decisions`, or `models`.
- `route`: the matched route template, never the raw URL.
- `method`: the bounded HTTP method.
- `status_code`: the numeric HTTP response status.
- `client_id`: the UUID of the authenticated gateway client.
- `client_name`: the unique configured name of the authenticated gateway client.
- `provider`: the configured provider type.
- `model`: the resolved, catalog-controlled provider model when explicitly approved.
- `outcome`: a bounded result such as `success`, `rejected`, `timeout`, `cancelled`, or `error`.
- `reason`: a bounded error or rejection category defined in code.
- `domain`: a known configuration domain.
- `operation`: a known store operation.

The following values are forbidden as metric labels:

- API keys or credential references.
- End-user identifiers that were not established by gateway authentication.
- Request, response, or trace identifiers.
- Prompts, response content, or arbitrary headers.
- Raw URLs or query strings.
- Free-form error messages.
- Arbitrary provider response fields.

Client labels are populated only from `AuthenticatedClient`; they are never copied from an
arbitrary request field. A client row with `client_type = 'user'` is therefore supported, but an
end user hidden behind a service client is not separately identifiable. Request IDs and trace IDs
belong in logs and traces.

#### Client-scoped views

Request-level metrics include both `client_id` and `client_name`. The UUID keeps identity stable;
the name makes Prometheus, Grafana, and Datadog filtering understandable to operators. Client names
are unique in PostgreSQL, but renaming a client creates a new historical `client_name` series. The
UUID still links the series before and after the rename.

The gateway uses these sentinel values when no authenticated client exists:

| Request | `client_id` | `client_name` |
|---|---|---|
| Protected route with invalid or missing credentials | `unauthenticated` | `unauthenticated` |
| Public operational route such as `/health` | `not_applicable` | `not_applicable` |

One client-labelled metric supports both client and overall views. The gateway does not emit a
duplicate overall counter:

```promql
# Overall request rate
sum(rate(llm_mesh_http_requests_total[5m]))

# Request rate by client
sum by (client_id, client_name) (rate(llm_mesh_http_requests_total[5m]))
```

Client labels apply only to data-plane request, provider, policy, usage, fallback, and streaming
metrics. Configuration, Redis, PostgreSQL, process, and runtime metrics remain client-agnostic.
Scraped client metrics are suitable for operational dashboards, but durable usage events remain
the source for billing, reconciliation, and exact historical reporting.

### 3.6 Initial metric contract

#### HTTP lifecycle

```text
llm_mesh_http_requests_total{client_id,client_name,route,method,status_code}
llm_mesh_http_request_duration_seconds{client_id,client_name,route,method}
llm_mesh_http_requests_in_flight{client_id,client_name,route}
```

`http_request_duration_seconds` measures until the response body completes or the client
disconnects. For non-streaming responses this is the normal request duration. For SSE it includes
the stream lifetime.

#### Provider lifecycle

```text
llm_mesh_provider_requests_total{client_id,client_name,api,provider,model,outcome}
llm_mesh_provider_request_duration_seconds{client_id,client_name,api,provider,model,outcome}
llm_mesh_gateway_overhead_duration_seconds{client_id,client_name,api,outcome}
```

One provider attempt increments `provider_requests_total`, including each fallback attempt.
Provider duration measures the complete upstream attempt. Gateway overhead measures time spent in
gateway work outside provider waiting where the request path can calculate it reliably.

#### Policy enforcement and fallback

```text
llm_mesh_authentication_failures_total{reason}
llm_mesh_policy_rejections_total{client_id,client_name,api,policy,reason}
llm_mesh_fallback_attempts_total{client_id,client_name,api,outcome}
llm_mesh_fallback_exhausted_total{client_id,client_name,api}
```

`policy` is a bounded value such as `model_permission`, `rate_limit`, or `quota`. A rate-limit or
quota rejection increments both the HTTP response metric and the policy metric; the two serve
different operational questions. Authentication failures have no authenticated identity and use
their dedicated client-agnostic metric.

#### Usage

```text
llm_mesh_tokens_total{client_id,client_name,api,provider,model,direction}
```

`direction` is `input` or `output`. Tokens are recorded only when the provider reports valid usage.
This counter is operational telemetry, not an exact billing ledger: process crashes, missing
provider usage, and scrape timing can make it incomplete.

#### Streaming

```text
llm_mesh_stream_time_to_first_event_seconds{client_id,client_name,api,provider,model}
llm_mesh_stream_duration_seconds{client_id,client_name,api,provider,model,outcome}
llm_mesh_stream_disconnects_total{client_id,client_name,api}
```

The first-event metric measures from the beginning of the provider attempt until the first
provider event is received. Stream duration ends on provider completion, gateway error, or client
disconnect.

#### Configuration and stores

```text
llm_mesh_configuration_reload_total{domain,outcome}
llm_mesh_configuration_last_success_timestamp_seconds{domain}
llm_mesh_store_operations_total{store,operation,outcome}
llm_mesh_store_operation_duration_seconds{store,operation,outcome}
```

Configuration metrics distinguish initial loads from refreshes through a bounded `operation` or
`phase` value. Store metrics use `postgres` and `redis` as initial `store` values.

### 3.7 Request and streaming lifecycle

HTTP middleware records the matched route, increments the in-flight value, starts a timer, and
records the final status and duration. It must wrap the response body because receiving an Axum
`Response` does not mean an SSE body has completed.

A completion guard records exactly one terminal outcome:

```text
success | client_error | gateway_error | provider_error | timeout | cancelled
```

Dropping an unfinished streaming body records `cancelled` and increments the disconnect counter.
Provider attempts are measured separately from the client-facing stream so slow clients do not
inflate provider latency.

Fallback records every upstream attempt. A request that succeeds on its second provider attempt
therefore produces two provider-attempt observations, one fallback attempt, and one client-facing
HTTP request observation.

Usage counters are updated once from the final usage information. Intermediate stream events must
not repeatedly add cumulative token totals.

### 3.8 Logs and trace alignment

The existing `tracing` logs remain the initial logging mechanism. Metric recording should use the
same bounded outcome and reason vocabulary as logs so operators can move from a dashboard to a log
query without translating terms.

Distributed tracing can later add OpenTelemetry spans around:

```text
HTTP request
├── authentication
├── routing and permission
├── quota and rate-limit admission
├── provider attempt 1
├── provider attempt 2 (fallback)
└── usage reconciliation
```

Trace context follows the W3C propagation format. Trace IDs may be attached to logs and, later, to
histogram exemplars. They are never regular metric labels.

Audit and usage events require a separate design because they need persistence, delivery, retry,
and loss guarantees that aggregated metrics do not provide.

### 3.9 Failure behavior

Metric recording is best-effort and must never change a request's result. Specifically:

- A collector being unavailable has no effect because collection is pull-based.
- Recording an individual metric must not return an error to business logic.
- A `/metrics` encoding failure affects only that scrape request.
- Invalid telemetry configuration detected during startup may fail startup rather than silently
  run with an unexpected configuration.
- Shutdown releases the metrics provider after request draining completes.

### 3.10 Performance and cardinality controls

Metric recording must not perform network or disk I/O. Histograms use predefined boundaries suited
to gateway and provider latency rather than creating client-side quantiles.

Before adding a label, the implementation must establish its maximum expected cardinality. The
product of all labels on one metric must remain operationally bounded. Client identity is an
intentional exception to a general preference for low-cardinality dimensions: gateway clients are
expected to represent a bounded catalog of teams and services rather than every developer using
those services. Client labels are therefore permitted only on the request-level metrics listed in
this RFC. If the product model moves toward large numbers of individual end-user credentials, this
decision must be revisited.

The implementation should benchmark the HTTP-only and streaming paths with metrics enabled and
disabled. The RFC does not set a final overhead target; selecting that target is an unresolved
question.

### 3.11 Deployment

Deployment configuration belongs outside the gateway binary:

- Prometheus deployments can use pod annotations or a `ServiceMonitor` to scrape `/metrics`.
- Datadog deployments can use Agent Autodiscovery/OpenMetrics annotations for the same endpoint.
- The public ingress must not route `/metrics`.
- Kubernetes target labels such as cluster, namespace, pod, and environment are added by the
  collector rather than emitted by the application on every metric.

The gateway exposes the telemetry contract; deployment owners choose collection, retention,
dashboards, and alerts.

### 3.12 Delivery phases

#### Phase 1: Foundation and HTTP metrics

- Initialize OpenTelemetry metrics and the Prometheus registry.
- Expose `/metrics`.
- Record request count, duration, status, and in-flight requests.
- Add endpoint and middleware tests.

#### Phase 2: Data-plane domain metrics

- Record provider attempts and provider duration.
- Record authentication, permission, quota, and rate-limit rejections.
- Record fallback attempts and exhaustion.
- Record token usage for valid provider usage responses.

#### Phase 3: Streaming and operational metrics

- Record time to first event, stream duration, cancellation, and disconnects.
- Record configuration reload and store-operation metrics.
- Add initial dashboards, scrape configuration, and alerts.

#### Phase 4: Trace and audit alignment

- Export distributed traces through OTLP.
- Correlate traces with structured logs and optional metric exemplars.
- Define durable audit and usage-event delivery in a separate RFC.

The V1 release can select one or more complete phases. It should not take isolated metrics from a
later phase without also implementing their lifecycle and cardinality rules.

## 4. Drawbacks and Risks

- Every instrument adds code paths and tests that must remain aligned with gateway behavior.
- Poor label choices can create excessive time-series cardinality and monitoring cost.
- Client labels multiply request-level series by the number of configured clients.
- Client names are visible to internal metric collectors, and renames split name-based history.
- `/metrics` exposes operational details and must remain off the public ingress.
- Per-process counters reset when a pod restarts; collectors must aggregate across pods and time.
- Scraped metrics can miss increments immediately before a crash and are unsuitable for billing.
- Measuring complete SSE lifecycles requires wrapping response bodies and handling cancellation.
- Provider and gateway timing boundaries must be defined carefully to avoid misleading latency.
- OpenTelemetry adds dependencies and initialization/shutdown lifecycle management.
- Prometheus and Datadog may represent histogram and resource attributes differently.

## 5. Rationale and Alternatives

### 5.1 Direct Datadog integration

Rejected as the default. It couples the gateway binary and configuration to one vendor. Datadog's
Agent can scrape the same OpenMetrics endpoint as Prometheus, so direct integration provides little
initial value.

### 5.2 Prometheus-specific instrumentation only

This is simpler for metrics alone, but it creates a second instrumentation model when traces are
added. OpenTelemetry metrics with a Prometheus exporter preserve the simple scrape model while
keeping instrumentation backend-neutral.

### 5.3 Push every metric through OTLP

Deferred. OTLP is appropriate when a deployment already operates a collector, but requiring a
collector increases the minimum local and Kubernetes setup. A pull endpoint gives V1 a smaller
operational dependency and remains compatible with both target backends.

### 5.4 Derive metrics from logs

Rejected. Log-derived metrics require backend-specific parsing, can be expensive, and do not offer
the same histogram, gauge, or cardinality controls as application instruments.

### 5.5 HTTP middleware metrics only

Rejected as the complete design. Middleware can measure traffic and status but cannot explain
provider latency, fallback, policy rejection, token usage, or configuration failures.

### 5.6 Do nothing

The gateway would be deployable but difficult to operate. Provider incidents, Redis failures,
policy rejections, and gateway regressions would be indistinguishable without manually inspecting
logs.

## 6. Compatibility and Migration

This proposal does not change the public `/v1` API or database schema. `/metrics` is a new
operational endpoint and is not part of the client API compatibility contract.

Metric names and label meanings become an operational contract once an implementation is released.
Breaking changes require a deprecation period or a new metric name. Adding a label to an existing
metric is also treated as a contract change because it changes the resulting time series.

Deployment can be incremental:

1. Deploy the gateway with metrics enabled but no collector.
2. Verify `/metrics` internally.
3. Add Prometheus or Datadog scrape configuration.
4. Add dashboards and alerts after observing normal traffic ranges.

Rollback removes the scrape configuration and rolls back the gateway. No data migration or Redis
cleanup is required.

## 7. Unresolved Questions

1. Which delivery phases are required for V1?
2. Should `/metrics` use the existing listener for V1 or a separate administrative listener?
3. Should metrics be enabled by default in every environment?
4. Is the resolved `model` label acceptable, or should model-level aggregation happen only in
   durable usage data?
5. What client-catalog size and total time-series count should trigger a cardinality review?
6. Which histogram boundaries represent expected gateway, provider, and streaming latency?
7. What maximum metric-recording overhead is acceptable in latency and throughput benchmarks?
8. Which process and Tokio runtime metrics should be enabled initially?
9. Should gateway overhead be recorded directly, derived from traces, or both?
10. Which initial dashboards and alerts are required before production readiness?
11. Should distributed tracing be part of V1 or follow after the metrics phases?
