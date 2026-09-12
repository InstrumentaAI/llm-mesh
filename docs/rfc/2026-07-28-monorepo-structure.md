# RFC 2026-07-28-monorepo-structure — llm-mesh Monorepo Structure

- **Start Date:** 2026-07-28
- **Author(s):** TBD
- **Status:** Draft
- **Tracking Issue / PR:** TBD

---

## 1. Executive Summary

This RFC establishes a monorepo for llm-mesh: a Rust-native LLM gateway, a separate Python client SDK, and cross-component tests. The structure keeps deployable gateway code, distributable SDK code, and end-to-end validation independent while allowing shared documentation and automation.

## 2. Motivation and Goals

llm-mesh needs one source of truth for its public API, gateway behavior, SDK compatibility, and release validation. A monorepo makes coordinated changes straightforward during the initial product phase without coupling the gateway runtime to the Python SDK.

- **Goals:** Define clear ownership boundaries; support independent gateway and SDK builds; provide a home for integration and performance tests; leave room for future SDK languages.
- **Non-Goals:** Mandate a workspace/build tool before implementation; publish multiple SDKs in v1; implement the gateway architecture itself.

## 3. Proposed Design

```text
llm-mesh/
├── llm-mesh-gateway/       # Rust/Axum gateway service
├── llm-mesh-sdk/
│   └── python/             # Python client SDK
├── test-suite/             # Integration, E2E, and performance tests
├── docs/
│   └── rfc/                # Architecture decisions
├── scripts/                # Developer and release tooling
├── .github/workflows/      # CI workflows
├── docker-compose.yml      # Local development stack
└── README.md
```

`llm-mesh-gateway` owns the Rust service, its Cargo manifest, service tests, and container definition. `llm-mesh-sdk/python` owns the Python package, examples, and SDK tests. `test-suite` tests the public gateway API and SDK-to-gateway flows; it must not rely on gateway internals.

The gateway structure follows the [Rust-Native Gateway](./2026-07-29-rust-native-gateway.md) RFC. The Python SDK communicates only through the versioned HTTP/SSE interface, which lets it be versioned and released independently.

## 4. Drawbacks and Risks

- Coordinated changes can increase CI time as the repository grows.
- A shared repository requires clear ownership and release conventions to avoid accidental SDK or API breakage.
- Multiple language toolchains add local-development and CI complexity.

## 5. Rationale and Alternatives

A monorepo is preferred for v1 because API, SDK, and integration changes can be reviewed and tested together. Separate repositories were rejected because they add cross-repository release and compatibility overhead before component boundaries are stable. Keeping the Python SDK inside the gateway repository does not make Python a gateway dependency; it remains a separate client package.

## 6. Compatibility and Migration

This introduces the initial repository layout and has no deployed users or data to migrate. Components may be moved into their designated directories incrementally. If the structure proves unsuitable, component directories can later be extracted without changing the public gateway API.

## 7. Unresolved Questions

1. Should the Rust gateway use a Cargo workspace at the repository root or remain independently managed initially?
2. Which CI checks must run for documentation-only, gateway-only, SDK-only, and cross-component changes?
3. What release/versioning policy should govern the gateway and Python SDK?
4. When should TypeScript or Go SDK directories be introduced?
