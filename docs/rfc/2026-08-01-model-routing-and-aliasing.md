---
title: 'RFC 2026-08-01-model-routing-and-aliasing — Model Routing and Aliasing'
type: rfc
status: draft
owners: []
last-updated: 2026-08-01
related: ['2026-07-28-monorepo-structure', '2026-07-29-rust-native-gateway', '2026-08-01-architecture-principles']
---

# RFC 2026-08-01-model-routing-and-aliasing — Model Routing and Aliasing

**Status:** Draft, for discussion
**Date:** 2026-08-01

## The problem

Every request names a model, and the gateway has to turn that name into a concrete provider call before anything else runs. This RFC covers resolution (turning the name into one or more targets) and routing (which target is used, and in what order). Resolution runs server-side; see [architecture-principles](./2026-08-01-architecture-principles.md) for why, and for the vocabulary used here.

## Proposal

### Naming: raw names and aliases

Two ways to name a model:

- **Raw provider name** (`gpt-4o-mini`) when you want that exact model. This is the default, so a team already using OpenAI's official client can move to the gateway by changing only the address it points at (its `base_url`), with no code changes.
- **Alias** (`openai-small`) when you want a stable name you can repoint later. When a model is deprecated or you switch providers, you edit one line in the alias config and every caller using the alias moves with it. Aliases are opt-in.

### Resolution

Resolution runs after auth and before budget and the provider call. It reads the request's `model` and optional `fallback` list and produces an ordered target list, where a target is `{ provider, provider_model }`. Each name resolves the same way:

1. **Alias match:** if the name is in the alias config, resolve it to that alias's target.
2. **Raw model:** otherwise, if raw passthrough is on and the name is a known provider model, resolve to that target.
3. **Neither:** reject with a 4xx (unknown model).

`model` is the primary target; each entry in `fallback` resolves the same way and appends in order. The response reports the concrete `provider_model` that served the request.

### Routing

The router tries the primary target first and, if it fails, moves to the next in order. The order comes from the request: the caller sends an optional `fallback` list of model names (raw or alias) alongside `model`.

```json
{
  "model": "openai-small",
  "fallback": ["gpt-4o", "claude-3-5-haiku"],
  "messages": [{"role": "user", "content": "..."}]
}
```

Fallback lives in the request, not the alias, so raw-name callers get it too. `fallback` is a non-standard field, so a stock OpenAI client sends it via `extra_body`; see [architecture-principles](./2026-08-01-architecture-principles.md) for how request extensions fit the drop-in contract.

In v1 routing is static: the gateway follows the order you give it (primary, then your fallback list) and does not choose targets by live conditions like cost, speed, or load. That live "pick the best target right now" behavior is dynamic routing, and it is deferred to a later RFC. Executing the calls, including retries and failover across the list, is RFC-2's job.

### Alias config

```yaml
aliases:
  openai-small: { provider: openai, model: gpt-4o-mini }
  openai-large: { provider: openai, model: gpt-4o }
```

An alias maps a name to one target and carries nothing else: no fallback (per-request) and no params. Params (`max_tokens`, `temperature`, and so on) are set per request by the caller. Aliases are global to the gateway; a caller wanting more can layer its own config on top. Editing the file takes effect on gateway redeploy.

## Alternatives considered

- **Fallback in the alias config.** Rejected; per-request fallback also covers raw names.
- **Alias pinning (`alias@version`).** Rejected; a raw model name already gives a fixed exact target.
- **Dynamic routing (cost, latency, load).** Deferred to a later routing RFC.

## How we'll know it's working

- A stock OpenAI client with a raw model name works unchanged.
- A request's `fallback` list serves the next target when the primary fails, for raw and aliased primaries.
- Repointing an alias is a one-line config edit and shows up in the response.
- Unknown models are rejected clearly.
