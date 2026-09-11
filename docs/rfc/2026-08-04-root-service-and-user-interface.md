# RFC 2026-08-04-root-service-and-user-interface — Root Service and Future Control Plane

- **Start Date:** 2026-08-04
- **Author(s):** TBD
- **Status:** Draft
- **Tracking Issue / PR:** TBD

---

## 1. Executive Summary

This RFC introduces the llm-mesh root service: the Rust HTTP entry point for the V1 gateway data plane. V1 serves programmatic requests under `/v1/*` and operational health endpoints; a user interface and control plane are explicitly deferred to a future version.

## 2. Motivation and Goals

llm-mesh needs a clear external boundary before individual gateway capabilities are implemented. Applications need predictable data-plane paths for inference requests and operators need health endpoints, without coupling V1 to an unfinished control-panel design.

### Vocabulary

- **Data plane:** The request path that receives application or SDK inference requests, applies gateway behavior, and calls model providers. In V1, the data plane is served under `/v1/*`.
- **Control plane:** The administrative path that configures and governs the data plane, including providers, aliases, keys, policies, and users. It is deferred beyond V1 and reserved under `/admin/v1/*`.

- **Goals:** Define stable data-plane route namespaces; keep the API versioned; expose operational health endpoints; reserve a future-safe boundary for management functions.
- **Non-Goals:** Design or implement a user interface or control panel; define control-plane authentication or authorization; add a separate frontend deployment; change the API operations defined in the [Rust-Native Gateway](./2026-07-29-rust-native-gateway.md) RFC.

## 3. Proposed Design

The root service is an Axum application in `llm-mesh-gateway`. In V1 it owns HTTP routing for the gateway API and operational endpoints. Future control-plane routes must remain isolated from the request-processing path.

### Architecture Diagram

```text
Application or SDK ─────→ /v1/* data-plane API
                              │
Health checks ──────────→ /health and /ready
                              │
                     llm-mesh root service
                              │
                   routing, providers, storage

Future: admin UI / automation → /admin/v1/* control-plane API
```

### API/Schema Changes

| Route namespace | Purpose | Example request |
|---|---|---|
| `/v1/chat/completions` | Generates a response from an ordered conversation of role-based messages; the primary V1 inference endpoint. | `POST /v1/chat/completions` with `{"model":"openai-small","messages":[{"role":"user","content":"Explain Rust."}]}` |
| `/v1/completions` | Generates a continuation from a plain-text prompt; retained for compatibility with completion-style clients. | `POST /v1/completions` with `{"model":"openai-small","prompt":"Rust is a language that"}` |
| `/v1/embeddings` | Converts text into numeric vectors for similarity search, retrieval, clustering, and related tasks. | `POST /v1/embeddings` with `{"model":"embedding-small","input":"How do I reset my password?"}` |
| `/v1/models` | Lists models and aliases available through the gateway. | `GET /v1/models` |
| `/health` | Returns success when the gateway process is alive and able to respond. | `GET /health` |
| `/ready` | Returns success only when the gateway can safely receive inference traffic and its required dependencies are available. | `GET /ready` |
| `/docs` | Reserved future API-documentation endpoint; not served in V1 | — |
| `/admin/v1/*` | Reserved future control-plane API namespace; not served in V1 | — |

Example: the gateway process has started, but Redis is unavailable:

```text
GET /health → 200 OK
GET /ready  → 503 Service Unavailable
```

The `/v1/*` namespace is the V1 public data-plane API. Its initial operations are those defined in the [Rust-Native Gateway](./2026-07-29-rust-native-gateway.md) RFC, including `/v1/chat/completions`, `/v1/completions`, `/v1/embeddings`, and `/v1/models`.

The reserved `/admin/v1/*` namespace is for future configuration and operational APIs, such as provider, model, key, policy, and user management. It must use distinct authentication and authorization from the data plane and must not call provider clients, storage implementations, or gateway internals directly.

### Data-plane router structure

This structure covers only V1 HTTP routing and handlers. Provider integration, policy enforcement, storage, and other gateway internals are intentionally outside this router structure.

```text
src/
├── main.rs                 # Starts the root service
├── routes.rs               # Nests /v1 and registers /health and /ready
├── app_state.rs            # Shared service state
├── health.rs               # Health and readiness handlers
└── api/
    └── v1/
        ├── mod.rs          # Combines V1 route groups
        ├── chat.rs         # /v1/chat/completions
        ├── completions.rs  # /v1/completions
        ├── embeddings.rs   # /v1/embeddings
        └── models.rs       # /v1/models
```

### Code Examples

```rust
let app = Router::new()
    .nest("/v1", api_v1_router)
    .route("/health", get(health))
    .route("/ready", get(readiness));
```

## 4. Drawbacks and Risks

- Adding a future control plane to the root service could couple its release cadence and resource usage to the data plane.
- A control plane requires a clear authentication and authorization model before it can expose sensitive operations.
- Route namespaces must be reserved early to avoid breaking URLs later.
- Embedded assets can increase binary size; separately served assets increase deployment complexity.

## 5. Rationale and Alternatives

One data-plane root service is preferred for V1 because it is simple to deploy and gives applications one well-defined inference entry point. A control plane or separate frontend service is deferred because it adds deployment, CORS, authentication, and version-coordination complexity before those requirements are known.

Exposing unversioned API routes was rejected because it makes backward-compatible evolution harder. Placing UI features inside `/v1/*` was rejected because browser pages are not part of the programmatic API contract.

## 6. Compatibility and Migration

This is a new route structure with no existing traffic to migrate. All inference endpoints must be introduced under `/v1/*`; future API versions can use separate namespaces such as `/v2/*`. `/admin/v1/*` is reserved now to avoid a future collision with the data plane.

When introduced, the control plane may share the root service or run as a separate deployment. It must not change the gateway data-plane API contract.

## 7. Unresolved Questions

1. Should the control plane share the data-plane service or be a separate deployment?
2. Should control-plane access use the same host, an `/admin/*` path, or a dedicated admin subdomain?
3. What authentication, RBAC, SSO, and audit requirements apply to control-plane users?
4. Which configuration resources should the first control-plane APIs manage?
5. Which readiness dependencies are required before `/ready` returns success?
6. How should a future V2 API router be structured so it can add endpoints without breaking V1 clients or duplicating shared gateway behavior?
