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

Three ways to name a model:

- **Raw provider name** (`gpt-4o-mini`) when it uniquely identifies one configured model. This remains compatible with existing OpenAI clients.
- **Catalog name** (`local-openai/gpt-4o-mini`) when the same provider model is available through more than one provider connection.
- **Alias** (`openai-small`) when you want a stable name you can repoint later, rather than naming a specific model. Aliases are opt-in.

"Repoint" means changing what the alias maps to, in the alias config, without any caller changing their request.

**Example.** The alias config maps the name to a model:

```yaml
# aliases.yaml (in the gateway)
openai-small: { provider: openai, model: gpt-4o-mini }
```

A caller sends `{"model": "openai-small", ...}` and the gateway routes it to `gpt-4o-mini`. Later `gpt-4o-mini` is deprecated, so you change one line:

```yaml
# aliases.yaml (in the gateway)
openai-small: { provider: openai, model: gpt-5-mini }
```

The caller still sends `{"model": "openai-small", ...}` unchanged and now gets `gpt-5-mini`. Every caller using the alias moves at once, with no change on their side. Had they hard-coded `gpt-4o-mini`, each one would have to be found and updated by hand.

### Resolution

Resolution runs after auth and before budget and the provider call. It reads the request's `model` and optional `fallback` list and produces an ordered target list, where a target is `{ provider, provider_model }`. Each name resolves the same way:

1. **Alias match:** if the name is in the alias config, resolve it to that alias's target.
2. **Catalog-name match:** otherwise, if the name is a known catalog name, resolve to that target.
3. **Unique raw model:** otherwise, if the name matches exactly one configured provider model, resolve to that target.
4. **Ambiguous raw model:** if multiple provider connections expose that raw model name, reject with a 4xx and require a catalog name.
5. **Neither:** reject with a 4xx (unknown model).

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

Fallback lives in the request, not the alias, so raw-name callers get it too. `fallback` is a non-standard field, so OpenAI's official library sends it via `extra_body` (see [architecture-principles](./2026-08-01-architecture-principles.md), "Where configuration lives").

If the primary target fails and no `fallback` was provided, the gateway returns the error to the caller, the same as calling that provider directly. Fallback is opt-in, so with none there is no alternate target and the failure surfaces normally. Retrying the same target on a transient error is separate: it is operator-configured and is RFC-2's concern.

In v1 routing is static: the gateway follows the order you give it (primary, then your fallback list) and does not choose targets by live conditions like cost, speed, or load. That live "pick the best target right now" behavior is dynamic routing, and it is deferred to a later RFC. Executing the calls, including retries and failover across the list, is RFC-2's job.

### Alias config

```yaml
# aliases.yaml (in the gateway)
openai-small: { provider: openai, model: gpt-4o-mini }
openai-large: { provider: openai, model: gpt-4o }
```

The alias config is maintained in the gateway, as a config file it loads. Callers never see or send it. An alias maps a name to one target, nothing more. It does not carry a fallback list or request params. Fallback is set per request (see Routing), and params like `max_tokens` and `temperature` are set per request by the caller. Aliases are global to the gateway, the same for every caller. Editing the file takes effect on gateway redeploy.

## Alternatives considered

- **Fallback in the alias config.** Rejected; per-request fallback also covers raw names.
- **Alias pinning (`alias@version`).** Rejected; a raw model name already gives a fixed exact target.
- **Dynamic routing (cost, latency, load).** Deferred to a later routing RFC.

## How we'll know it's working

- OpenAI's official library, using a raw model name, works unchanged.
- A duplicate raw model name is rejected as ambiguous while each qualified catalog name resolves independently.
- A request's `fallback` list serves the next target when the primary fails, for raw and aliased primaries.
- Repointing an alias is a one-line config edit and shows up in the response.
- Unknown models are rejected clearly.

## Open questions

- **Alias configuration lifecycle:** In V1, aliases are stored in gateway configuration files and take effect on redeploy. Long term, aliases should move to PostgreSQL and be managed through the admin control plane. This avoids rebuilding and redeploying gateway images for frequent alias-only changes, allowing authorized administrators to update an alias while the gateway remains live.
