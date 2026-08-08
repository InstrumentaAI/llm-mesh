# RFC 0003: Gateway Configuration Management

- **Start Date:** 2026-08-08
- **Author(s):** TBD
- **Status:** Draft
- **Tracking Issue / PR:** TBD

---

## 1. Executive Summary

llm-mesh needs gateway-wide configuration for provider connections, model routing, and future client authentication and policy. This RFC proposes one validated in-memory `GatewayConfiguration` model: V1 creates it from a deployment-managed file, while a future control plane becomes the authoritative source without requiring the data plane to be rewritten.

## 2. Motivation and Goals

Gateway-wide settings must not be supplied by each caller because the gateway, rather than an SDK, enforces them consistently. V1 has no control plane, so operators need a safe, practical way to provide these settings; however, treating a file format as the gateway's internal configuration model would make a later control plane migration unnecessarily invasive.

- **Goals:**
  - Define a V1 configuration source outside the gateway image and source repository.
  - Keep the gateway dependent on a validated configuration snapshot rather than YAML, a database, or a specific secret-management vendor.
  - Separate bootstrap and machine settings from managed operational settings.
  - Establish a migration path from file-backed V1 configuration to control-plane-managed configuration.
  - Fail gateway startup clearly when required configuration is absent or invalid.
- **Non-Goals:**
  - Building the control plane, administrative UI, or administrative APIs.
  - Defining the complete authentication, authorization, policy, or secret-manager design.
  - Live configuration updates in V1.
  - Selecting a cloud, orchestration platform, or secret-management vendor.

## 3. Proposed Design

### V1 configuration lifecycle

The V1 gateway receives a read-only configuration file from its deployment environment. The file is not baked into the container image and must not be committed to the repository when it contains deployment-specific or sensitive values.

At startup, the gateway parses the file, validates it, and converts it to one internal `GatewayConfiguration` value. The data plane uses that value for its lifetime. An invalid configuration prevents the gateway from starting; a configuration change takes effect through a controlled reload or rolling restart.

Plaintext provider credentials and plaintext client API keys are not configuration values. The configuration may contain a reference to a deployment-provided secret or a one-way verifier such as a client API-key hash. The operator chooses how secrets are delivered to the gateway.

### V1 deployment configuration

The gateway image contains the Rust application only. Deployment-managed configuration is supplied separately and mounted read-only when the gateway starts:

```text
Gateway container image
  └─ llm-mesh Rust binary

Deployment configuration
  ├─ /opt/llm-mesh/configs/gateway.yaml  ← structured gateway-wide settings
  └─ secret mounts or references  ← provider credentials and other secrets
```

The external file can describe complex settings for multiple callers without putting those settings in each caller application or in the gateway image. For example:

```yaml
callers:
  - id: billing-service
    api_key_hash: "<one-way verifier>"
    allowed_models:
      - openai-small
      - embedding-small
    rate_limit:
      requests_per_minute: 600

  - id: support-service
    api_key_hash: "<one-way verifier>"
    allowed_models:
      - openai-large
    rate_limit:
      requests_per_minute: 120
```

The exact authentication and policy fields will be defined by their own RFCs. This example establishes that caller-specific settings are gateway configuration, not caller-provided request data.

V1 operators manage changes as a configuration release:

```text
Configuration repository or deployment system
                |
                | validate and publish a new configuration version
                v
      updated read-only configuration mount
                |
                | controlled reload or rolling restart
                v
        gateway instances with the new snapshot
```

The configuration repository and deployment mechanism are operator choices. A Kubernetes deployment might use ConfigMaps and Secrets; a VM deployment might use a protected file installed by its configuration-management system.

### Architecture Diagram

```text
V1

Operator-managed configuration file
                |
                | parse and validate at gateway startup
                v
      GatewayConfiguration snapshot
                |
                v
    llm-mesh data plane (routing, future authentication and policy)

Future

Control-plane API/UI --> control-plane database --> configuration distribution
                                                    |
                                                    v
                                      GatewayConfiguration snapshot
                                                    |
                                                    v
                                           llm-mesh data plane
```

The data plane's input is the same validated snapshot in both stages. Only the source that creates and distributes the snapshot changes.

### Configuration domains

The internal model groups gateway-wide settings by domain. The exact Rust fields will be introduced by their feature RFCs, but the boundary is:

```rust
struct GatewayConfiguration {
    bootstrap: BootstrapConfiguration,
    providers: ProviderConfiguration,
    routing: RoutingConfiguration,
    authentication: AuthenticationConfiguration,
}
```

- `bootstrap` contains settings needed to start this gateway process, such as its listener and, later, the control-plane connection details.
- `providers` contains provider definitions and references to provider credentials.
- `routing` contains gateway-managed settings such as model aliases.
- `authentication` will contain client identity records and credential verifiers when the authentication design is implemented.

This schema is a domain model, not a commitment to one external file format or database schema. V1 may represent it in YAML; a future control plane may store it across PostgreSQL tables and map those records to the same gateway model.

### Service interfaces and source ownership

Gateway services must depend on interfaces that provide the information they require, rather than on a configuration file, YAML parser, or database client. This rule applies to every gateway-wide value that V1 initially loads from `gateway.yaml`. The implementation behind an interface owns how that information is obtained.

At the source boundary, a configuration provider owns the current validated `GatewayConfiguration` snapshot:

```rust
trait GatewayConfigurationProvider {
    fn current_configuration(&self) -> GatewayConfiguration;
}
```

Services consume narrow, domain-specific interfaces rather than the raw YAML document or a broad configuration map:

```text
Gateway service
        |
        +-- ClientIdentityProvider       → client identities and credential verifiers
        +-- ModelRoutingProvider         → aliases and routing settings
        +-- ProviderConfigurationProvider → provider definitions and credential references
        +-- future BudgetPolicyProvider  → budgets and policy settings
                |
                v
      V1: validated snapshot loaded from gateway.yaml
      Future: validated snapshot distributed by the control plane
```

The exact relationship between the general configuration provider and each domain provider is an implementation detail. A V1 domain provider may read from one immutable in-memory `GatewayConfiguration` snapshot; a future provider may read from an updated locally cached snapshot. In either case, gateway services do not parse YAML, access configuration files, or query the control-plane database directly.

Authentication is one example. Its boundary is a client-identity provider: authentication receives client identity records and credential verifiers from this interface, then applies the gateway's authentication rules.

```rust
trait ClientIdentityProvider {
    fn current_identities(&self) -> ClientIdentitySnapshot;
}

struct AuthenticationService<P: ClientIdentityProvider> {
    identity_provider: P,
}
```

The names and exact method signatures are illustrative. The required separation is:

```text
Authentication service
        |
        | requests current client identities through ClientIdentityProvider
        v
ClientIdentityProvider implementation
        |
        +-- V1: validated identity snapshot loaded from gateway.yaml
        |
        +-- Future: validated identity snapshot distributed by the control plane
```

This keeps every gateway service stable when the source evolves. The V1 implementations can serve a static in-memory snapshot created at startup. Future implementations can serve updated local snapshots populated by control-plane distribution, without changing service request handling or caller-facing API formats.

### Source boundary

The gateway startup path consumes a `GatewayConfiguration`, not raw YAML:

```rust
fn start_gateway(configuration: GatewayConfiguration) {
    // Build the data plane from validated gateway-wide settings.
}
```

In V1, the configuration-loading code produces that value from a file. Later, control-plane distribution produces the same value from a locally cached or delivered configuration snapshot. Request handlers do not parse configuration files and do not query the control-plane database for each request.

### Future control-plane ownership

When a control plane exists, it becomes authoritative for operational settings that administrators change: model aliases, provider routing settings, client identities, API-key verifiers, budgets, and policies. The gateway's local file remains, but becomes bootstrap-only:

```yaml
listen:
  host: 0.0.0.0
  port: 8080

control_plane:
  endpoint: https://control-plane.internal
  credential_reference: gateway-control-plane-identity
```

The control plane then creates and distributes the current operational configuration snapshot. The distribution mechanism is intentionally open: polling, push, or a local agent/cache are all possible designs.

## 4. Drawbacks and Risks

- V1 changes require an operational rollout, so a newly added client key or changed alias is not immediately active.
- Maintaining both bootstrap configuration and control-plane-managed configuration introduces a boundary operators must understand.
- A future gateway may briefly use a stale local snapshot if configuration distribution is delayed or unavailable.
- Poor file permissions, secret references, or deployment practices can expose sensitive configuration. Operators must protect configuration mounts and their secret-delivery mechanism.
- The stable internal model must evolve carefully as new gateway features add fields.

## 5. Rationale and Alternatives

The proposed snapshot boundary gives V1 a deployable configuration path without treating V1's file as a permanent management system. It also keeps request-path performance and availability independent of a control-plane database lookup.

- **Control plane from V1.** Rejected for now because it requires administrative APIs, persistence, identity, and operational UI before the gateway's V1 data plane exists.
- **Read raw YAML throughout the gateway.** Rejected because every feature would become coupled to V1 file layout and require a later refactor for control-plane configuration.
- **Environment variables only.** Rejected because structured domains such as provider definitions, aliases, and future client identities are difficult to validate, review, and rotate as individual environment variables.
- **Query the control plane on every request.** Rejected because it adds request latency and makes the data plane unavailable when the control plane is unavailable.
- **Do nothing.** The gateway would have no consistent owner or lifecycle for the settings it must enforce.

## 6. Compatibility and Migration

This RFC introduces no caller-facing API change. V1 operators supply the full gateway configuration file at deployment time and apply changes through a controlled restart or reload.

The future migration preserves the gateway's internal `GatewayConfiguration` model. A control plane first becomes the author and persistent store for an equivalent configuration snapshot; gateways can then be migrated from file-backed to control-plane-backed delivery through a staged rollout. The file remains available for bootstrap settings and as a rollback path while the control-plane delivery path is being validated.

If control-plane configuration delivery fails, an operator can roll back a gateway to the last validated local configuration snapshot or the V1 file-backed configuration, then investigate the failed update without changing caller API behaviour.

## 7. Unresolved Questions

- What V1 file format and path-selection mechanism should be standardised?
- Should V1 support a safe file reload, or require only rolling restarts for configuration changes?
- How should configuration versions, validation, atomic updates, and rollback be represented?
- Should future distribution use polling, push, or a local configuration agent/cache?
- Which secret-reference format should the gateway support without coupling to a specific secret manager?
- Which configuration domains must be global versus scoped to a tenant or project when multi-tenancy is introduced?
