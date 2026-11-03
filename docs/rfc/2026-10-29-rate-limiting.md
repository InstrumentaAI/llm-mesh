# Rate Limiting

- **Start Date:** 2026-10-29
- **Author(s):** Reemy Maria D'Souza
- **Status:** Draft
- **Tracking Issue / PR:** TBD

---

## 1. Executive Summary

The gateway limits how many requests are made per time window, per client, per model, or both. A request is accepted only if it is within every policy that matches it. A rejected request is not counted. Redis counters are grouped so that each group is checked and updated in one atomic step. When Redis is unreachable, requests are rejected with `503`, as budget enforcement does.

## 2. Motivation and Goals

### 2.1 The problem

This example is used throughout the RFC. Two policies apply to client `client1`, and one applies to all clients sending to `model1`:

| Policy | Client | Model | Limit |
|---|---|---|---|
| P1 | `client1` | any | 10 requests per second |
| P2 | `client1` | any | 1,000 requests per hour |
| G | any | `model1` | 500 requests per minute |

G keeps the total from all clients within the provider's limit for `model1`. P1 and P2 both limit `client1`. P1 limits bursts, which is how fast `client1` can send. P2 limits volume, which is how much `client1` sends in total. Each one on its own still allows a lot of traffic:

- P1 alone allows 10 × 3,600 = 36,000 requests in an hour.
- P2 alone allows all 1,000 requests in the first second of the hour.
- Together they allow at most 10 requests in any second and at most 1,000 in the hour.

A client can have any number of policies, including one or none. The example uses two because several policies on one request are what make counting hard.

1. Each policy has one counter in Redis for its current window.
2. A request from `client1` to `model1` is accepted only if P1, P2, and G are all below their limits. Then all three counters increase by one.
3. Two requests from `client1` can arrive at the same time. Each one reads the counters, checks them, and increases them. If these are separate Redis commands, the two requests' commands interleave. Suppose P1's counter is 9: nine requests were accepted this second, so there is room for one more. Both requests read 9, both accept, and the counter reaches 11.
4. So reading, checking, and increasing must run as one step that no other request can interrupt.
5. Redis supports this with Lua scripts, a standard Redis feature. The gateway sends Redis a short script, and Redis runs the whole script as one command. Redis runs one command at a time, so no other request's commands run in the middle of the script. Budget enforcement already uses [a script](https://github.com/InstrumentaAI/llm-mesh/blob/ed5c1a62c1c9726887b5d5ba306296259d06b2b8/llm-mesh-gateway/src/stores/redis.rs#L20-L27) to increase a counter and set its expiry in one step.
6. Redis Cluster spreads keys across several primary nodes using slots. Each key belongs to one of 16,384 slots. Redis picks the slot by hashing the key name. Each primary owns a range of slots.
7. A script can only use keys in one slot, because the script runs on one primary and slots can move between primaries.
8. A key name can contain a hash tag: a part inside `{}`. When a key has a hash tag, Redis hashes only that part, so keys with the same hash tag are in the same slot. The [storage model](./2026-09-09-postgresql-and-redis-storage-model.md) names counters `llm-mesh:rate-limit:{<policy_uuid>}:<window_id>`, with the policy's UUID as the hash tag. P1, P2, and G each have a different UUID, so they are in different slots, and one script cannot check all three.
9. Without one script, each counter is checked and increased separately. If P1 rejects a request after P2 was increased, P2 counts a request that was rejected.

[Rust-Native Gateway](./2026-07-29-rust-native-gateway.md) leaves the Redis strategy for rate limits open, in [open question 2](https://github.com/InstrumentaAI/llm-mesh/blob/ed5c1a62c1c9726887b5d5ba306296259d06b2b8/docs/rfc/2026-07-29-rust-native-gateway.md?plain=1#L116). This RFC answers it.

### 2.2 Goals and non-goals

- **Goals:**
  - Limit the number of requests in a time period, such as 10 per second, per client, per model, or both.
  - Accept a request only if it is within every policy that matches it.
  - Leave every counter unchanged when a request is rejected.
- **Non-Goals:**
  - Token limits. Budget enforcement limits tokens.
  - Default policies that give every client its own limit unless the client has its own policy. Each client's policies are configured directly.
  - Per-provider policies. Providers set their limits per model, so per-model policies cover them.
  - Blocking abusive callers, such as counting rejections or temporary bans. This belongs in front of the gateway.
  - Sliding windows, which count the requests in the last `window_seconds` before each request. Fixed windows (§3.2) are used instead.
  - Serving requests while Redis is unreachable. The gateway already fails closed: `/ready` fails and budget checks return `503`. Changing that is a gateway-wide decision for a separate RFC.

## 3. Proposed Design

### 3.1 Policies

```text
rate_limit_policies
  id              UUID PRIMARY KEY
  client_id       UUID NULL REFERENCES clients(id) ON DELETE CASCADE
  model_id        UUID NULL REFERENCES models(id) ON DELETE CASCADE
  limit_value     BIGINT NOT NULL CHECK (limit_value > 0)
  window_seconds  INTEGER NOT NULL CHECK (window_seconds > 0)
  enabled         BOOLEAN NOT NULL DEFAULT TRUE
  created_at      TIMESTAMPTZ NOT NULL
  updated_at      TIMESTAMPTZ NOT NULL

  UNIQUE NULLS NOT DISTINCT (client_id, model_id, window_seconds)
```

A null `client_id` or `model_id` means "any". A `model_id` identifies one model at one provider, because `models` is unique on `(provider_id, name)`.

| `client_id` | `model_id` | Applies to | Example |
|---|---|---|---|
| set | null | that client, all models | `client1` may send 10 requests per second in total (P1) |
| set | set | that client, that model | `client1` may send 100 requests per hour to `model1` |
| null | set | all clients together, that model | all clients together may send 500 requests per minute to `model1` (G) |
| null | null | all clients together, all models | all clients together may send 5,000 requests per minute |

A policy matches a request when its client is "any" or the request's client, and its model is "any" or the request's model. Every matching policy applies, so a request is rejected if any one of them is at its limit. A policy with a null `client_id` has one counter shared by all clients.

Two policies for the same client, model, and window are not allowed. The lower limit would always decide, and the other policy would have no effect. P1 and P2 are allowed because their windows differ. `NULLS NOT DISTINCT` makes two nulls count as equal, so two "any client" policies for the same model and window are also rejected.

`ON DELETE CASCADE` deletes a client's or model's policies when the client or model is deleted. `SET NULL` is not used, because a null `client_id` means "any client" and would turn a deleted client's limit into a limit on all clients.

`enabled` lets a policy be switched off and on without deleting it, for example to prepare a policy before it applies or to pause a limit during an incident. Disabled policies are not loaded.

The table leaves out the storage model's `metric` column. Every policy counts requests.

The gateway loads enabled policies into an in-memory snapshot, like client identities. Routing produces a provider and that provider's model name, not a `model_id`. So the snapshot stores each policy's model as its provider and model name, read from `models` and `providers` when policies load, and requests are matched on those. A request that matches no policy makes no Redis call. The gateway is not ready until the first snapshot loads.

### 3.2 Windows

Counters use fixed windows: time is divided into back-to-back blocks of `window_seconds`, and each policy has its own counter for each block, starting at zero. Each block has a number, `window_id = floor(unix_seconds / window_seconds)`. Every request in the same block gets the same `window_id`.

Example with small numbers, separate from the §2.1 example: a policy allows 3 requests per 10 seconds. Seconds 100 to 109 are window 10, and seconds 110 to 119 are window 11.

| Time | Window | Count before | Result | Count after |
|---|---|---|---|---|
| 101 | 10 | 0, no counter yet | accepted | 1 |
| 103 | 10 | 1 | accepted | 2 |
| 105 | 10 | 2 | accepted | 3 |
| 107 | 10 | 3 | rejected | 3 |
| 110 | 11 | 0, no counter yet | accepted | 1 |

At 110 the window number changes, so a new counter is used, starting from 0. Nothing is reset.

### 3.3 Redis keys

Counters are split into two groups: the counters of a client's own policies, and the counters of policies with no client. Each group's keys share one hash tag, so each group is in one slot:

```text
llm-mesh:rate-limit:{client:<client_uuid>}:<policy_uuid>:<window_id>
llm-mesh:rate-limit:{global}:<policy_uuid>:<window_id>
```

In the §2.1 example, P1 and P2 are `client1`'s policies, so both keys have the tag `{client:client1-uuid}` and are in one slot. G has no client, so its key has the tag `{global}`.

The key ends in the `window_id`. In the §3.2 example, requests at times 101 to 107 use the key ending in `:10`, and the request at time 110 uses the key ending in `:11`.

When the admission script (§3.5) creates a key, it sets the key to expire at the end of its window. The gateway passes that time to the script: in the §3.2 example, (10 + 1) × 10 = 110. Redis deletes expired keys itself. The gateway runs no cleanup.

This replaces the storage model's key, which uses the policy UUID as the hash tag (step 8 of §2.1).

### 3.4 Where the check runs

The check runs after routing and before the provider call. Routing resolves the requested model name, which can be an alias, to a concrete model. Policies match the concrete model, so repointing an alias does not move traffic out from under a limit. This is the same rule the storage model uses for model permissions.

[Rust-Native Gateway](./2026-07-29-rust-native-gateway.md) places the rate limit before routing. That order cannot match policies by model, so this RFC moves the check after routing.

Each handler that routes a request calls the check, as chat and responses call the budget check. `/v1/models` does not route a request and is not rate-limited.

Policies with no model are checked once per request. Policies with a model are checked before each attempt, against the model that attempt calls. A fallback is tried only when the attempt before it fails, so its policies are checked only then. A failed attempt stays counted, because the provider received it. A model at its limit is skipped like a failed attempt, and the request is rejected with `429` only when every model in the request is at its limit.

### 3.5 Admission

```mermaid
flowchart LR
    S1["1. Client check<br/>P1, P2"] -->|pass| S3["3. Global check<br/>G"]
    S3 -->|pass| S5["5. Accept<br/>call the provider"]
    S1 -->|reject| S2["2. Reject: 429<br/>no counter changed"]
    S3 -->|reject| S4["4. Undo<br/>P1, P2 decreased by 1"]
    S4 --> R["Reject: 429<br/>counters back as before"]
```

The admission uses two scripts: the **admission script**, which checks counters and increases them only if all are below their limits, and the **undo script**, which decreases counters. The gateway sends each script separately and waits for its result before sending the next. Each script runs without interruption.

1. The admission script, run on the client's slot, checks the counters of the client's matching policies, P1 and P2. If all are below their limits, it increases all of them and returns "accepted". If any is at its limit, it changes nothing and returns that policy.
2. If step 1 rejects, the request is rejected. No counter has changed.
3. The admission script, run on the `{global}` slot, checks the counters of the matching policies with no client, G.
4. If step 3 rejects, the undo script, run on the client's slot, decreases by one each key that step 1 increased, and the request is rejected. It uses the key names from step 1, so a window that ends between the steps does not cause a different key to be decreased. It skips keys that have already expired, so it never creates a key with no expiry.
5. If step 3 accepts, the request continues to the provider.

A step with no matching policies is skipped.

Example: `client1` sends its 11th request within one second. Step 1 finds P1's counter at 10, its limit, and rejects. P1, P2, and G are unchanged.

Example: G's counter is 500, its limit, for this minute, and `client1` is under P1 and P2. Step 1 increases P1 and P2. Step 3 rejects. Step 4 decreases P1 and P2. Between steps 1 and 4, P1 and P2 are one higher than the accepted count. This is the only case where a rejected request is counted, and only for that moment.

Example: G's counter is 500, its limit, and `client1` sends a request to `model2`. G does not match `model2`. Only P1 and P2 are checked, and the request is accepted.

### 3.6 Rejection response

A rejected request returns `429 Too Many Requests`:

```json
{
  "error": {
    "message": "rate limit exceeded",
    "type": "rate_limit_error",
    "param": null,
    "code": "rate_limit_exceeded"
  }
}
```

`Retry-After` is the number of seconds until the rejecting policy's window ends, rounded up. When P1 rejects, this is 1. The code `rate_limit_exceeded` is different from budget's `quota_exceeded`, so callers can tell them apart.

### 3.7 Redis unavailable

If a script fails with a connection error or timeout, the request is rejected with `503 Service Unavailable`. If step 1 had already increased counters, the gateway runs the step 4 undo. If the undo also fails, the extra count remains until those windows end. This matches budget enforcement, which returns `503` when it cannot reach Redis.

### 3.8 Phases

**Phase 1: client policies.** Only policies with a `client_id` and no `model_id` are loaded, such as P1 and P2. All of a request's policies are in the client's slot, so admission is one call to the admission script, made once per request. Steps 3 and 4 of §3.5 do not run.

**Phase 2: model and global policies.** Policies with a `model_id` and policies with no client, such as G, are loaded. This phase ships with fallback routing, because model policies are checked before each attempt (§3.4).

Both phases use the same table and keys, so phase 2 needs no migration.

## 4. Drawbacks and Risks

- Fixed windows allow up to twice the limit across a window boundary: 10 requests at the end of one second and 10 at the start of the next.
- All global counters are in one slot, so one Redis node runs the global check for every request that matches a policy with no client.
- While Redis is down, every request that matches a policy is rejected.
- If Redis fails after step 1 and the undo also fails, P1 and P2 keep the extra count until their windows end.
- Each handler must call the check. A new handler that does not call it is not rate-limited.
- The gateway identifies a provider by its type, such as OpenAI. Two provider rows of the same type cannot be told apart when matching policies, so a policy on one also applies to the same model name at the other.

## 5. Rationale and Alternatives

- **One key per policy, every attempt counted.** Each counter is increased separately, and the request is rejected if any is over its limit. Rejected requests use up the policies they passed. Rejected: rejected requests must not count.
- **One key per policy, undo on rejection.** As above, then each increased counter is decreased on rejection. This needs one Redis call per policy, and every rejection leaves counters briefly too high. Grouping keys needs two calls, or three when the global check rejects, and limits the undo to the client's counters.
- **Redis transactions instead of a script.** `MULTI` and `EXEC` run several commands without interruption, but the commands are fixed before any of them runs, so a transaction cannot read a counter and then decide whether to increase it. `WATCH` with `MULTI` and `EXEC` can, but it retries whenever another request changes a counter first. Rejected: a script reads, decides, and writes in one command with no retries.
- **Check before routing, as middleware.** Every route is covered without handler changes. Rejected: the model is not known before routing, so policies cannot match by model.
- **Local counters when Redis is unavailable.** Each gateway instance counts in memory until Redis returns. Rejected: while Redis is down, `/ready` fails, so Kubernetes sends the gateway no traffic, and budget checks reject chat and responses requests. The local counters would not run.
- **Fail open when Redis is unavailable.** No limits during an outage. Rejected: a looping client is unbounded.
