# llm-mesh RFCs

This directory contains Request for Comments (RFC) documents for architectural decisions and major features in the llm-mesh project.

## Index

| Date | Title | Status | Description |
|------|-------|--------|-------------|
| 2026-07-28 | [Monorepo Structure](./2026-07-28-monorepo-structure.md) | draft | Initial monorepo structure for llm-mesh-gateway, llm-mesh-sdk, and test-suite |
| 2026-07-29 | [Rust-Native Gateway](./2026-07-29-rust-native-gateway.md) | draft | Rust gateway core with native provider clients and a separate Python SDK |

## RFC Process

1. **Draft** - Proposal is open for discussion
2. **Accepted** - Proposal has been approved and should be implemented
3. **Rejected** - Proposal has been rejected with reasoning documented
4. **Superseded** - Proposal has been replaced by a newer RFC

## Creating a New RFC

1. Copy the local [RFC template](./_template.md)
2. Name the file `YYYY-MM-DD-<slug>.md`
3. Add your row to this README.md in the same PR
4. Keep it focused - an RFC is a proposal, not a spec
