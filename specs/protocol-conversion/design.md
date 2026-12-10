# Protocol conversion design boundaries

This document explains the boundaries behind the
[protocol-conversion contract](spec.md) and the
[Responses to Messages pair](responses-messages/spec.md). Provider endpoint and
operation ownership remain with [Integration support](../integrations/spec.md);
gateway ownership remains with the [product contract](../product/spec.md#model-gateway).

## Decisions

| Pressure | Considered alternative | Decision and reason |
| --- | --- | --- |
| Clients and Providers speak different protocols | Normalize every request into one universal message format | Keep native forwarding and add explicit pairwise conversion. A universal format cannot preserve provider-specific tools, reasoning, or stream semantics, and it would become a second protocol authority. |
| One upstream serves several protocols | Give the Gateway one preferred protocol or infer a target from endpoint similarity | Convert only through a declared request-to-upstream pair. Endpoint availability and pair eligibility are separate facts, so no request silently changes shape. |
| Where conversion is declared | Model, Model alias, integration registry, or a separate route resource | Declare it on the Provider. Conversion is a transport property of one access instance, like its endpoints; it applies to every model and route the instance serves without copying settings or creating another resource. |
| One Provider may need several conversions | Allow arbitrary many-to-many graphs or chains | Permit one direct mapping per request protocol, with a native target and no chains. Each request has one deterministic destination and one declared loss set. |
| Every Messages endpoint could be a target | Treat protocol names as sufficient qualification | Require integration eligibility. A protocol family is not proof that an integration's client, plan, and operation restrictions admit converted traffic. |
| A converted request is a new upstream operation | Register converted operations or widen the integration map | Reuse the target protocol's declared operation, base, authentication, and client identity. Conversion adds no upstream capability and therefore no operation. |
| Callers send fields the target cannot represent | Drop unknown fields and report success | Reject unsupported fields; permit only an explicitly bounded discard list with declared effects. A success must not hide a semantic loss. |
| A caller omits a value the target requires | Invent a fixed default or reject every such request | Permit one pair-declared structural substitution where the target cannot express omission. The Responses-to-Messages pair uses the selected model's declared output capacity for the required `max_tokens`; the source is recorded, and any other missing required value is rejected. |
| A caller expects server-side continuation | Store converted responses locally or map IDs across providers | Keep the gateway stateless for conversion. Reject provider-side state requests rather than emulate a store or create cross-provider identity. |
| Reasoning is requested | Convert encrypted reasoning, signatures, or summaries | Convert only an effort control the pair defines. Reasoning content, summaries, signatures, and encrypted content have no cross-provider equivalence and are not synthesized. |
| The client protocol is authoritative | Rewrite the response to the upstream protocol's identity | Keep the request protocol's shape and public model identity; keep upstream identity in diagnostics. A converted response must read as the protocol the caller selected. |
| A conversion fails after delivery starts | Retry or splice another candidate | Never replay or splice after delivery. Emit the request protocol's terminal failure and retain partial evidence. |

## Target scenario

The motivating chain is one client protocol through the gateway to a provider
that serves a different native protocol:

```text
DSH (openai-responses) → tmax gateway → StepFun Messages operation → step-5-preview
```

The Provider declares the conversion; the route declares the request protocol;
the Agent entry selects the route:

```toml
[providers.stepfun]
integration = "stepfun-token-plan"

[providers.stepfun.conversions]
responses = "messages"

[[model_aliases]]
id = "step-5-preview"
protocols = ["chat-completions", "messages", "responses"]
candidates = ["stepfun/step-5-preview"]
```

A relayed DSH entry then selects `step-5-preview` with protocol `responses` and the
`openai-responses` native API. The same alias can keep its native protocols for
other clients. A direct entry to `stepfun` cannot select `responses`, because
only the gateway has the conversion.

The StepFun contract currently qualifies `step-5-preview`. Using another Step
model in this scenario requires its own provider-scope and model-authorization
change; conversion eligibility does not widen that scope.

The DSH Responses path omits `max_output_tokens` when the session has no
per-request cap. Messages requires `max_tokens`, so rejection would make the
target scenario impossible without first managing a client-side budget. The pair
therefore uses the selected model's declared output capacity, records the source,
and documents that an omitted client budget can allow a longer or costlier
response. A supplied value is never changed.

Model IDs are illustrative. The selected integration's own model and product
scope remains authoritative; conversion eligibility adds no model permission.

## Invariants

1. **No declaration, no conversion.** Native endpoint availability alone decides
   which protocols a Provider serves; conversion sources add served protocols only
   through an eligible declaration.
2. **One step, one destination.** A target is a native endpoint. A conversion
   source is never a target of another conversion.
3. **Request protocol owns identity.** Route publication, selection, binding key,
   effort-map scope, and response shape follow the request protocol. The upstream
   protocol is destination evidence.
4. **No new upstream fact.** Conversion cannot make an undeclared operation,
   endpoint, model, plan, account, or client identity available.
5. **Closed world.** Only pair-defined request fields are accepted; declared
   discards are finite, documented, and semantically bounded.
6. **No state transfer.** Response, conversation, file, cache, and reasoning IDs
   never cross the conversion boundary or become local resumable state.
7. **One terminal outcome.** A delivered stream ends completed, incomplete, or
   failed exactly once; no failure becomes success.
8. **Provider failure stays truthful.** Upstream status, type, and message remain
   observable even when the envelope changes.
9. **Evidence keeps both sides.** Diagnostics and usage retain request and
   upstream protocols; a single value never aliases both.

## Why not a universal intermediate format

A canonical conversation model would need to represent every protocol's tools,
reasoning controls, refusals, citations, cache controls, identifiers, and stream
states. The lowest common denominator silently loses semantics; a rich model
becomes a second provider protocol with its own compatibility claims. Pair
contracts keep each loss local, testable, and attributable to one declared
mapping. They also let the product add one pair without widening every other
pair's promises.

## Why Provider scope

Endpoints, authentication, integration restrictions, and authorization already
belong to one Provider instance. Conversion decides which operation that instance
uses for a request it advertises. Placing the declaration there:

- avoids a per-model or per-alias copy of the same transport fact;
- lets a model alias continue to be a route over existing models rather than a
  converter;
- makes a conversion edit part of the same activation and rollback boundary as an
  endpoint or integration edit; and
- keeps different providers of the same service independently configurable.

A model-level declaration was rejected because protocol availability, eligibility,
and destination binding already follow the Provider; a model-level override would
create a second availability authority. An alias-level declaration was rejected
because concrete model access must be able to use the same conversion without an
alias record.

## Eligibility and provider restrictions

Protocol family names do not establish that a service permits converted traffic.
Each integration contract owns its operation set, client identity, plan
restrictions, and any conversion eligibility. A Provider may declare only a pair
its selected integration admits. This keeps the existing
[provider-specific boundaries](../integrations/spec.md#provider-specific-contracts)
authoritative and prevents conversion from becoming a route around native client
identity or account restrictions.

Eligibility is a local qualification statement. It does not claim that every
model on the service accepts the target operation, that a plan entitlement exists,
or that a client version was verified. Those remain documented, verified,
conditional, or unknown under the [support contract](../integrations/spec.md#support-contract).

## Loss policy

Three categories are kept separate:

| Category | Behavior |
| --- | --- |
| Structurally representable | Map field by field under the pair contract. |
| Bounded operational or optional-output hint | Discard only when the pair contract names it, its effect is documented, and it cannot change visible text, tool calls, stop conditions, authentication, or provider identity. A requested optional output the target cannot represent is a declared absence, not a fabricated substitute. |
| Everything else | Reject before dispatch with the field path. |

The discard category exists because real clients send cache-affinity and
reasoning-output hints that the target protocol cannot express. Silently
forwarding them is impossible; rejecting every such request would make a
declared conversion unusable. The list must stay small, typed, and owned by the
pair contract. It is not permission to drop arbitrary unknown fields.

## State boundary

Conversion is stateless. A request is served from the content the caller sends.
The Gateway does not:

- store a converted request or response for a later turn;
- translate `previous_response_id`, `conversation`, `store`, or `background` into
  local state;
- reuse provider-issued IDs across requests or providers;
- restore reasoning signatures, encrypted content, or thinking blocks from a
  previous conversion; or
- rebuild missing history.

A synthesized response ID is response-local and non-resumable. Clients that
require server-side continuation are incompatible with the pair and are blocked
before dispatch where the request states that requirement. A client that sends
complete history remains eligible.

## Reason and tool boundary

The pair converts tool definitions, tool choices, call IDs, argument deltas, and
tool results structurally. It does not invent a tool result, reorder a tool
exchange, or repair an invalid argument payload. A malformed exchange is a local
rejection.

Reasoning is split into control and content:

| Aspect | Converted | Reason |
| --- | --- | --- |
| Effort selection | Only where the pair names a target control | An explicit structural correspondence, never an inferred quality equivalence. |
| Reasoning summary | No | A summary is not the source reasoning, and the target may not expose one. |
| Thinking or reasoning text | No | Cross-provider content has no faithful representation. |
| Encrypted content or signatures | No | They are provider-bound opaque material; local storage or synthesis would fabricate state. |
| Disabled reasoning (`none`/`off`) | No | The target has no disable control; the pair omits the control and documents that the provider default may reason. |

A client that requests reasoning output explicitly is either served the declared
discard behavior or rejected by the pair contract; the choice belongs to that
contract and its documented limitations.

## Error boundary

The Gateway preserves the upstream HTTP status and the upstream error type and
message. The envelope changes to the request protocol's error shape; the content
does not become a locally invented class. Preserving status is deliberate: a
remapped status would hide an upstream distinction and could change a caller's
retry decision.

Two rendering paths stay distinct:

1. **Local conversion rejection** uses the Gateway's local error result and a
   stable local reason code. It never claims an upstream attempt.
2. **Upstream failure** keeps upstream evidence and is rendered in the request
   protocol's envelope. An alias fallback decision evaluates the upstream
   failure, not the rendered client envelope.

Rate-limit and retry hints are preserved only where the pair contract states a
protocol-neutral equivalent. The Gateway does not fabricate a header family.

## Streaming state machine

A converted stream is produced from the upstream protocol's events. The pair
contract fixes the mapping; the Gateway invariants are:

- item creation precedes its deltas;
- output indices are monotonic and stable for the delivered response;
- content indices are stable within one message item;
- terminal status is derived from the upstream stop reason and usage;
- a conversion or upstream protocol error after delivery becomes a terminal
  failure, not a truncated success; and
- cancellation closes the upstream body without a synthesized success.

The Gateway does not buffer a complete response to make streaming simpler. It may
buffer only the partial unit needed to parse the next event or to emit a
required completion event. No inference deadline, first-token deadline, or
artificial flush interval is introduced.

## Evidence and qualification limits

The design distinguishes:

- **Documented:** provider API documentation describes the fields and events used
  by the pair.
- **Client-qualified:** the named client version emits and consumes that subset.
- **Runtime-qualified:** an actual request through the Gateway succeeded for a
  named model, client, protocol pair, and transport.
- **Unknown:** everything else.

The pair contract records documented evidence. It does not claim that every
Messages service accepts `output_config.effort`, every client tolerates a
declared discard, or every model supports streaming tool calls. Those remain
qualification work for an implementation and its provider contract.

## Adding another pair

A new pair requires:

1. a child contract with request, response, event, error, usage, and loss tables;
2. at least one integration contract that declares eligibility;
3. publication, continuity, and effort rules that do not reinterpret an existing
   pair; and
4. evidence that the pair is distinguishable from a universal translator: finite
   fields, explicit rejects, and no synthetic provider state.

A pair that cannot meet those conditions stays unsupported. The product must not
accept a declaration merely because both protocol names exist.
