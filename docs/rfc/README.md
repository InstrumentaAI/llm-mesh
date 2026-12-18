# llm-mesh RFCs

This directory contains Request for Comments (RFC) documents for architectural decisions and major features in the llm-mesh project.

## Index

| Start Date | Title | Status | Description |
|------------|-------|--------|-------------|
| 2026-07-28 | [llm-mesh Monorepo Structure](./2026-07-28-monorepo-structure.md) | Draft | Repository structure for the gateway, Python SDK, and test suite |
| 2026-07-29 | [Rust-Native Gateway](./2026-07-29-rust-native-gateway.md) | Draft | Native Rust provider clients and a separate Python SDK |
| 2026-08-01 | [Architecture Principles](./2026-08-01-architecture-principles.md) | Draft | Foundational service, API, configuration, and vocabulary decisions |
| 2026-08-01 | [Model Routing and Aliasing](./2026-08-01-model-routing-and-aliasing.md) | Draft | Raw model resolution, stable aliases, and caller-directed fallback routing |
| 2026-08-08 | [Gateway Configuration Management](./2026-08-08-gateway-configuration-management.md) | Draft | V1 file-backed configuration and migration to control-plane-managed snapshots |
| 2026-09-09 | [PostgreSQL and Redis Storage Model](./2026-09-09-postgresql-and-redis-storage-model.md) | Draft | Durable PostgreSQL entities and transient Redis data-plane state |
| 2026-08-04 | [Root Service and Future Control Plane](./2026-08-04-root-service-and-user-interface.md) | Draft | V1 data-plane entry point with a reserved future control-plane namespace |
| 2026-09-04 | [Provider Integration](./2026-09-04-provider-integration.md) | Draft | Common provider interface, internal types, OpenAI and Anthropic adapters, streaming, errors |
| 2026-10-29 | [Rate Limiting](./2026-10-29-rate-limiting.md) | Draft | Request-count limits with co-located Redis counters and local fallback |
| 2026-11-22 | [Gateway Observability](./2026-11-22-gateway-observability.md) | Draft | Vendor-neutral metrics, Prometheus/OpenMetrics export, and phased telemetry delivery |
## RFC Process

1. **Draft** - Proposal is open for discussion
2. **Under Review** - Proposal is being reviewed
3. **Approved** - Proposal has been accepted for implementation
4. **Rejected** - Proposal has been rejected with reasoning documented

## Creating a New RFC

1. Copy the local [RFC template](./_template.md)
2. Name the file `YYYY-MM-DD-<slug>.md`
3. Add your row to this README.md in the same PR
4. Keep it focused - an RFC is a proposal, not a spec

RFCs are identified by their `YYYY-MM-DD-<slug>` name, not by a number.

RFCs preserve proposals and architectural reasoning. They are not the live product contract; use
the [current documentation](../README.md) for implemented behavior.
