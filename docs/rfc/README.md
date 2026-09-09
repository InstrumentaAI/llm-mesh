# llm-mesh RFCs

This directory contains Request for Comments (RFC) documents for architectural decisions and major features in the llm-mesh project.

## Index

| RFC | Start Date | Title | Status | Description |
|-----|------------|-------|--------|-------------|
| 0001 | 2026-07-28 | [llm-mesh Monorepo Structure](./2026-07-28-monorepo-structure.md) | Draft | Repository structure for the gateway, Python SDK, and test suite |
| 0002 | 2026-07-29 | [Rust-Native Gateway](./2026-07-29-rust-native-gateway.md) | Draft | Native Rust provider clients and a separate Python SDK |
| 0003 | 2026-08-01 | [Architecture Principles](./2026-08-01-architecture-principles.md) | Draft | Foundational service, API, configuration, and vocabulary decisions |
| 0004 | 2026-08-08 | [Gateway Configuration Management](./2026-08-08-gateway-configuration-management.md) | Draft | V1 file-backed configuration and migration to control-plane-managed snapshots |
| 0005 | 2026-08-20 | [In-Memory Data Path for Extreme Scale](./2026-08-20-in-memory-data-path.md) | Draft, exploratory | Database-independent request processing with asynchronous snapshots, leases, and event delivery |
| 0003 | 2026-08-04 | [Root Service and Future Control Plane](./2026-08-04-root-service-and-user-interface.md) | Draft | V1 data-plane entry point with a reserved future control-plane namespace |
n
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
