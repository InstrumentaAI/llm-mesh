# RFC 0005: Portable Model Contracts

- **Start Date:** 2026-08-19
- **Author(s):** TBD
- **Status:** Draft
- **Tracking Issue / PR:** TBD

---

## 1. Executive Summary

llm-mesh will support portable model contracts: named, versioned declarations of what an application requires from a language model, independent of any specific provider or model. A contract allows the gateway to select and fall back only between compatible targets while callers continue to use the OpenAI-compatible API.

This RFC defines the purpose, ownership, and use of portable contracts. It intentionally does not define the final contract schema or matching algorithm. V1 is limited to text-language requests; multimodal contracts are deferred to V2.

## 2. Motivation and Goals

An alias or explicit route answers, "Which targets should receive this request?" It does not express why those targets are interchangeable. As providers add different forms of tool calling, structured output, reasoning, and context limits, an ordered fallback can select a target that accepts the request but cannot preserve its required technical contract.

A portable model contract instead answers, "What must any selected target support?" The gateway uses that declaration to prevent technically incompatible routing and fallback.

### Goals

- Separate application requirements from provider and model names.
- Allow an operator to define a reusable, named, and versioned contract.
- Validate that a target is eligible before sending a paid request.
- Restrict fallback to targets that satisfy the same contract.
- Keep contract invocation compatible with the existing OpenAI-style data-plane API.
- Explain why no eligible target could be selected.
- Establish V1 extension points without defining V2 multimodal behavior prematurely.

### Non-goals

- Guaranteeing identical model outputs, quality, style, or safety behavior across providers.
- Defining the exact contract document, database schema, or matching algorithm.
- Automatically discovering every capability of every hosted or self-hosted model.
- Selecting inference workers or performing KV-cache-aware worker routing.
- Supporting image, audio, video, or other multimodal contract requirements in V1.
- Replacing explicit aliases and operator-ordered fallback routes.

## 3. Proposed Design

### Two routing modes

llm-mesh supports two complementary ways to address models.

Model routing and alias semantics remain defined by the [Model Routing and Aliasing RFC](./2026-08-01-model-routing-and-aliasing.md) and are not redefined by this proposal.

**Explicit routing** uses a direct model name or an operator-defined alias with an ordered target list. The operator decides where requests go and in which fallback order.

**Contract routing** uses a portable contract. The operator defines what the application requires and which configured targets may be considered; the gateway selects only from eligible targets.

Both modes use the existing `/v1/*` endpoints. A caller selects a contract through the request's `model` value, using an unambiguous contract reference. The exact reference syntax is deferred to the implementation specification.

```text
POST /v1/chat/completions
          |
          +-- direct model or alias --> explicit target order
          |
          +-- contract reference ----> eligibility check --> routing policy
```

Portable contracts are opt-in. Existing direct-model and alias-based requests retain their existing behavior.

### What a portable contract represents

A contract is a stable application-facing promise about technical compatibility. In V1, it may describe language-model requirements such as:

- tool-calling support;
- structured-output support and required enforcement level;
- streaming support;
- minimum context capacity;
- supported request parameters;
- operational constraints such as approved targets, cost limits, or data location.

This list illustrates the contract's role and is not the final schema.

A contract does not claim that eligible models are behaviorally equivalent. Changing models may still change answer quality, wording, tool choice, latency, cost, and safety behavior. Application-level evaluations remain necessary when those properties matter.

### Illustrative example

The following example demonstrates how a contract is used. Its structure is illustrative and does not define the final contract schema.

An operator creates a contract for a text-based support agent and limits it to three approved targets:

```yaml
contract: support-agent
version: 1
project: customer-support

candidates:
  - openai/support-primary
  - anthropic/support-secondary
  - self-hosted/support-fallback

requires:
  tool_calling: true
  structured_output: strict
  streaming: true
  min_context_tokens: 32000

constraints:
  max_input_cost_per_million_tokens: 5.00
```

The caller references the contract through the normal OpenAI-compatible endpoint:

```json
{
  "model": "contract/support-agent@1",
  "messages": [
    {
      "role": "user",
      "content": "Find my most recent order and summarize its delivery status."
    }
  ],
  "tools": [
    {
      "type": "function",
      "function": {
        "name": "find_recent_order",
        "parameters": {
          "type": "object",
          "properties": {},
          "additionalProperties": false
        }
      }
    }
  ],
  "response_format": {
    "type": "json_schema"
  },
  "stream": true
}
```

Suppose the primary and secondary targets satisfy every requirement, while the self-hosted target supports tools and streaming but only best-effort structured output. The gateway may select the primary and fall back to the secondary. It must not fall back to the self-hosted target because that would violate the contract's strict structured-output requirement.

If neither eligible target is available, the gateway returns a compatibility or availability error rather than silently weakening the contract.

### Ownership and lifecycle

Contracts are managed configuration, not caller-supplied policy.

```text
Operator defines and versions a contract
              |
Project/application owns or is assigned the contract
              |
Client identity is authorized to invoke it
              |
Request names a specific contract version
              |
Session may retain routing affinity for that version
```

- **Operator:** creates, updates, and retires contracts through the control plane.
- **Project/application:** is the primary scope for a contract because application requirements are stable across its clients and sessions.
- **Client identity:** receives permission to use selected contracts and may have stricter budgets or policies.
- **Session:** may pin a contract version and selected target for continuity, but does not define the contract.
- **Request:** supplies inference input and may tighten allowed constraints where supported; it cannot weaken the contract.

Updating a contract creates a new version. Existing sessions and callers that reference an older supported version do not silently move to the new one.

### Target eligibility

Each configured target has model, provider-adapter, deployment, and operator-supplied capability information. Contract routing considers their effective intersection:

```text
effective target capability
  = provider adapter support
  + known model capability
  + deployment configuration
  + operator restrictions
```

The gateway first removes targets that cannot satisfy the contract or the concrete request. It then applies the contract's routing policy to the remaining candidates. A fallback is permitted only to another eligible candidate.

Unknown capability information is not treated as confirmed support. The gateway must fail conservatively or require an explicit operator override rather than risk an incompatible paid request.

When no target qualifies, the gateway returns a stable compatibility error containing the contract reference and non-sensitive rejection reasons. Routing-decision details are also available to operators through observability and audit data.

### Control plane and data plane

The control plane owns contract definitions, versions, candidate allowlists, client authorization, and target capability metadata. These values are included in the versioned `GatewayConfiguration` snapshot described by the gateway configuration RFC.

The data plane performs no database lookup for an individual request. It resolves the contract and selects an eligible target using the current validated in-memory snapshot.

### V1 boundary

**Deferred:** Portable model contracts are not an explicit V1 delivery requirement. V1 should preserve the architectural extension points needed to add this capability later without redesigning provider, routing, or configuration models.

V1 portable contracts apply only to text-language inference through the supported language endpoints. V1 may cover tools, structured text output, streaming, context limits, and operational constraints where the provider adapters can enforce them.

V2 may extend the same concept to multimodal inputs and outputs. The V1 internal model must therefore avoid assuming that all future capabilities are Boolean or that all content is text, but V1 will not expose or promise multimodal contract fields.

## 4. Drawbacks and Risks

- Capability metadata can become stale as providers change models and APIs.
- A contract may create a false impression that different models produce equivalent results; documentation and naming must emphasize technical compatibility only.
- Conservative handling of unknown capabilities may reduce availability until an operator supplies metadata.
- Contract versioning, authorization, and routing explanations add control-plane complexity.
- Supporting both explicit and contract routing creates two concepts users must understand.
- A contract language can grow into an unmaintainable policy system if V1 attempts to represent every provider-specific feature.

## 5. Rationale and Alternatives

### Only use ordered aliases

Ordered aliases are simple and remain supported, but they cannot prove that every fallback satisfies the request's requirements. They place compatibility maintenance entirely on the operator.

### Infer requirements only from each request

The gateway must inspect each request regardless, but request fields do not express all application constraints, such as approved providers, minimum guarantees, or data location. Repeating those constraints in every call also couples application code to routing policy.

### Let callers provide arbitrary contracts

Rejected as the default because callers could weaken governance, select unapproved targets, or create unbounded routing behavior. Callers invoke operator-managed contracts instead.

### Use one global contract per gateway

Rejected because different applications have different compatibility, cost, and governance requirements. Project-scoped contracts provide isolation without requiring per-session definitions.

## 6. Compatibility and Migration

Portable contracts are additive and opt-in. Direct model names and existing aliases continue to work unchanged. Contracts use the same caller-facing `/v1/*` endpoints, authentication, and normalized response formats.

Operators can introduce a contract alongside an existing alias, test its eligible targets, and migrate callers by changing only the `model` reference. Rollback consists of returning callers to the prior alias or contract version.

No multimodal compatibility commitment is made in V1. Adding multimodal contracts in V2 will require a new contract version rather than silently changing the meaning of a V1 contract.

## 7. Unresolved Questions

- What syntax distinguishes contract references from direct models and aliases?
- Which language-model requirements are included in the minimum useful V1 contract?
- How are project ownership and client authorization represented in the control plane?
- How are capability sources ranked when built-in metadata, provider discovery, and operator overrides disagree?
- What routing policies are supported after eligibility filtering?
- What compatibility error format should be exposed to callers?
- How long are retired contract versions supported?
- Should session affinity be automatic or explicitly requested by the caller?
