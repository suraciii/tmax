# Protocol conversion

**Authority**: This document owns explicit provider-scoped protocol conversion
for the local gateway: declaration, validation, publication, dispatch, failure,
and evidence boundaries. The
[Responses to Messages contract](responses-messages/spec.md) owns that pair's wire
mapping. The [product contract](../product/spec.md#model-gateway) owns gateway
behavior; [Integration support](../integrations/spec.md#protocol-conversion-eligibility)
owns which integrations may receive converted traffic and their endpoint and
operation maps; [Model selection](../model-routing/spec.md#model-aliases) owns
publication, selection, continuity, and effort;
[Configuration](../configuration/spec.md#provider-protocol-conversions) and
[provider commands](../cli/providers/spec.md) own persistence and grammar;
[Diagnostics](../diagnostics/spec.md#minimal-request-record) and
[usage analytics](../usage-analytics/spec.md#usage-records) own evidence.
Shared terms are defined in [CONTEXT.md](../../CONTEXT.md).

This is a target contract, not an implementation claim.

## Scope

A [protocol conversion](../../CONTEXT.md) is one explicit declaration on a
Provider: the gateway serves one request protocol by converting to a different
native protocol endpoint that the same Provider already publishes through its
integration. It is:

- **Gateway-only.** A direct native entry sends the upstream protocol directly
  and never converts.
- **Single-step.** The target must be a native endpoint, not another conversion.
  There are no chains, cycles, or transitive resolution.
- **Pair-specific.** Only a declared, qualified [conversion pair](../../CONTEXT.md)
  is supported. The initial set is `responses → messages`.
- **Explicit.** Without a declaration, a protocol the Provider does not natively
  serve remains unavailable and is rejected before dispatch. tmax never infers a
  conversion from model names, catalog data, endpoint similarity, or failure.
- **Not an upstream claim.** It uses the target protocol's declared operation,
  endpoint, authentication, and client-identity rules. It never declares a new
  upstream operation, endpoint, model capability, or entitlement.

The gateway must not introduce a universal intermediate conversation format or
convert between protocol families outside a declared pair contract. An additional
pair requires its own child contract and integration eligibility; the mechanism
does not imply support for the reverse direction.

## Declaration and validation

A Provider declares one directed mapping per request protocol under `conversions`
([schema](../configuration/spec.md#provider-protocol-conversions)):

```toml
[providers.stepfun.conversions]
responses = "messages"
```

All conditions must hold when the command runs, the file is loaded, the
configuration is validated, and the gateway starts. Invalid configuration is
rejected as a whole with the field path; it is never partially activated.

| Condition | Required behavior |
| --- | --- |
| Names | Both protocols are declared native protocols. An unknown name is invalid. |
| Direction | Request and target protocols differ; a self-conversion is invalid. |
| Pair support | The pair appears in the [supported pair index](#supported-pairs). An unsupported pair is rejected, even when both protocols exist. |
| Integration eligibility | The selected Provider integration declares the pair under [protocol-conversion eligibility](../integrations/spec.md#protocol-conversion-eligibility). `custom` is eligible for declared target bases; an integration without eligibility rejects every conversion. |
| Native target | The target protocol has a resolved native endpoint for this Provider under [endpoint resolution](../integrations/spec.md#endpoint-resolution). A missing target endpoint is invalid. |
| No ambiguity | The request protocol must not already have a native endpoint. A declaration that would compete with a native endpoint is invalid rather than a runtime preference. |
| No chain | The target is a native endpoint, not another conversion source. |
| Atomic edits | Integration, endpoint, and conversion edits are one validated change. Duplicate declarations and a set/clear pair for the same request protocol are rejected. |

A Provider may declare a conversion while it has no registered models or no
authentication; the declaration becomes usable only when the affected route is
otherwise eligible. A disabled Provider publishes no routes.

Removing or retargeting a conversion is an explicit destination change. It
affects new requests and existing bindings under [continuity](#continuity) and
must be previewable before activation.

The whole snapshot is validated with the edit. If removing or retargeting a pair
would leave an existing Model alias, route protocol, or relayed entry referencing
a protocol the Provider no longer serves, the edit is rejected with the affected
references. The caller must change that reference first. A valid edit reports the
bindings it will block; it never silently invalidates saved routes or moves a
session.

## Supported pairs

| Pair | Status | Wire contract |
| --- | --- | --- |
| `responses → messages` | Supported | [Responses to Messages](responses-messages/spec.md) |
| Any other directed pair of `chat-completions`, `responses`, and `messages` | Unsupported | Reject the declaration; no implicit behavior |

Pair support is a product fact, not a per-Provider qualification. A Provider may
be ineligible for a supported pair, but no declaration can create a pair the
product does not define.

## Served protocols and publication

A Provider's served protocols are its resolved native endpoint protocols plus the
request protocols it declares for eligible conversions. Served protocols add no
endpoint.

Served protocols are Provider-level availability facts, not per-model capability
qualification. A model may still reject the target operation. The upstream answer
remains authoritative, and local unverified evidence must not narrow publication
or block a configured request.

- Gateway publication exposes each enabled concrete model and model alias under
  its served protocols, including protocols served through conversion.
- A Model alias still declares its protocols and candidates; the alias is not a
  conversion resource and does not own a pair. Every candidate must serve every
  declared protocol, natively or through its Provider's conversion.
- A request for a protocol that a route does not serve must fail before candidate
  selection. Request content never widens publication.
- Direct native configuration uses only native endpoints. Selecting a protocol
  that a Provider serves only through conversion in a direct entry is invalid at
  application time, with the missing native endpoint identified.
- A relayed Agent entry that selects a concrete gateway model or alias is
  validated against served protocols; its native entry still points at the
  derived gateway Provider and the request protocol it explicitly selects.
- A gateway route probe uses a request body accepted by the route's conversion
  contract. A reachability probe does not create a conversion or qualify a
  provider.

An integration's eligible pairs are visible in integration inspection; a
Provider's declared conversions and derived served protocols are visible in
Provider inspection. Neither view claims that the `tmax-gateway` integration
converts: the derived gateway Provider serves its three protocols natively.

## Routing and dispatch

```mermaid
flowchart TB
    Request["Request: public ID and request protocol"] --> Served{"Does the selected route serve<br/>the request protocol?"}
    Served -->|native endpoint| Native["Destination protocol = request protocol"]
    Served -->|declared pair| Convert["Destination protocol = pair target<br/>Validate and convert the request"]
    Served -->|no| Reject["Reject before dispatch"]
    Native --> Dispatch["Dispatch to the selected provider, model, and authorization"]
    Convert --> Dispatch
```

1. The request protocol determines route lookup, model or alias publication,
   candidate eligibility, binding identity, effort-map scope, and the
   caller-facing response shape.
2. Selection resolves the concrete model, Provider, authorization, endpoint, and
   upstream protocol. A converted destination retains the pair and the target
   endpoint as part of the destination identity.
3. The gateway validates request conversion and builds the upstream native body
   only after selection and effort resolution. A conversion rejection is local
   and final: it is not an upstream attempt, cannot cause candidate replacement,
   and cannot trigger request fallback.
4. Dispatch uses the target protocol's declared operation, resolved endpoint, and
   provider authentication. Alias replacement, fallback, and credential handling
   do not select a different conversion or change the admitted pair.
5. Every fallback attempt converts from the same admitted request to that
   attempt's own upstream protocol. Conversion never retries, splices a response,
   or reinterprets a delivered stream.
6. An in-flight request retains its admission-time configuration, pair, and
   endpoints even when configuration activates while it runs.

## Request behavior

The pair contract owns the accepted field set and the exact mapping. This section
owns the conversion-wide boundary.

- **Closed world.** Conversion accepts only the fields the pair contract defines,
  including fields it explicitly discards with declared semantics. An unknown or
  unsupported field is rejected before dispatch with its field path. The gateway
  must not strip an unsupported field and forward a request that appears
  successful.
- **No state emulation.** Server-stored conversation, response, background,
  file, and cache identities are not converted, synthesized as resumable,
  reconstructed from local history, or redirected to another Provider. A request
  that requires provider-side state is rejected unless the pair contract defines
  a stateless form. A pair may carry exact upstream reasoning blocks in a
  client-held, destination-scoped reasoning replay token; that token is not
  server state, must not be stored, and must not be treated as resumable history.
- **Structural validation.** Malformed tool pairing, unrepresentable content, or
  a request that cannot form a valid upstream operation is a local rejection.
  The gateway does not fabricate tool results, messages, or history.
- **Required native inputs.** When the target protocol requires a request value
  that the request omits, conversion rejects and names the missing value. The one
  permitted exception is a pair-declared structural substitution: an omitted
  target-required output limit may use the selected model's declared output
  capacity. That value is recorded as a protocol-required substitution, never as
  a caller budget, and never overrides or caps a supplied value.
- **Caller identity.** Protocol-neutral qualified identity survives. The gateway
  adds only headers the target protocol requires and does not fabricate another
  client's identity. Integration-specific native client and session requirements
  still apply.
- **Declared discards.** A pair contract may discard only bounded operational
  hints whose loss it states, such as cache-affinity hints, reasoning-summary
  requests, or a reasoning-disable request with no target-protocol equivalent.
  The discard and its effect must be visible in documentation and must not change
  the requested text, tool calls, stop conditions, or authentication. Anything
  else is rejected.

## Response behavior

- The caller receives the request protocol's envelope, model identity, status,
  [output items](responses-messages/spec.md#response-mapping), usage projection,
  and error envelope. The upstream protocol and identity remain visible in local
  diagnostics, not as a fabricated client-protocol identifier.
- Locally synthesized response and item identifiers are protocol-shaped,
  response-local, and never accepted as continuation or resource references.
  Provider-issued response, conversation, file, cache, and resource identifiers
  do not cross the conversion boundary. Protocol association identifiers the
  pair explicitly maps, such as function-call correlation IDs, are not provider
  resource identities.
- A pair may return an encoded reasoning replay token in a client-protocol field.
  It is client-held replay evidence scoped to the same destination, not a
  provider resource identifier, a readable reasoning summary, or a local cache.
- Status conversion is finite and declared by the pair. A terminal status the
  pair cannot represent becomes an explicit protocol failure, not a silent
  success.
- Usage projection reports only observed counters. It never invents missing
  cache, reasoning, or total counters. The usage ledger keeps its own exclusive
  counters under the upstream protocol.
- Non-streaming and streaming requests both produce the request protocol's shape.
  The pair contract owns the event sequence and terminal guarantees.

## Streaming and cancellation

- A converted stream emits the request protocol's event types and ordering. Each
  event is valid on its own and carries a monotonic sequence number; deltas follow
  their item's creation event.
- Exactly one terminal event ends a delivered stream: completed, incomplete, or
  failed. No event follows it, and no `[DONE]` sentinel substitutes for a typed
  terminal event.
- An upstream stream error, truncation, malformed event, or unsupported upstream
  event after delivery begins ends with the request protocol's failed terminal
  event. The gateway never replays a request to obtain a cleaner stream.
- An error before response delivery keeps an HTTP error status and the request
  protocol's error envelope where one exists. It does not become a successful
  stream.
- Client cancellation stops upstream consumption as far as the transport allows,
  records the cancellation without a success terminal, and does not retry.
- Streaming support is not inferred from non-streaming support or from another
  provider. Qualification covers the pair's declared event set.

## Failure and fallback

| Condition | Observable behavior |
| --- | --- |
| Invalid conversion declaration | Reject save, reload, validation, or startup as a whole; name the field path; activate nothing. |
| Unsupported request field or value | Local rejection before dispatch with a stable conversion reason code and field path; no upstream contact, candidate replacement, or fallback. |
| Required upstream input missing | Local rejection naming the missing value; no metadata-derived substitution. |
| Sealed reasoning token on a native or differently scoped destination | Reject before dispatch; never forward the token to another upstream, drop it, re-sign it, or fallback with it. |
| Upstream HTTP error | Convert the error envelope; preserve upstream status, type, message, and protocol-neutral retry hints. The alias fallback policy evaluates the upstream failure before client-facing rendering. |
| Invalid upstream response before delivery | Local upstream-protocol failure; no delivered client stream. |
| Invalid, unsupported, or truncated upstream stream after delivery | Failed terminal event, retained partial usage evidence, no splice or replay. |
| Client cancellation or stop | Close upstream, retain interruption evidence, no success terminal. |
| Conversion removed or retargeted | Requests for the no-longer-served protocol are rejected; affected retained sessions are blocked, never reassigned. |

A conversion failure is not a provider quota signal, a credential revocation, or
permission to switch providers unless the existing fallback or quota contracts
independently apply.

## Continuity

A retained session binding records the request protocol it was established under
and the converted destination: selected Provider, model, authorization, pair, and
target endpoint. The request protocol remains part of the binding key.

- Retargeting or removing the pair, removing the target endpoint, changing the
  Provider integration, or losing the target authorization blocks continuation of
  an affected retained session. It must not silently move the conversation.
- Adding an unrelated conversion, changing another candidate, or adding a new
  Provider affects new sessions only.
- Stateless aliases keep re-evaluating their declared candidates per request;
  delivery never begins from more than one attempt.
- A request carrying a reasoning replay token is bound to that token's
  destination; it cannot fallback to another destination or be silently moved.
- In-flight requests keep their admission snapshot. Pre-dispatch blocking,
  session impact, and affected targets must be visible before activation under
  [configuration impact](../cli/configuration/spec.md#configuration-impact-data).

## Evidence

- The diagnostic request record keeps the request protocol and the upstream
  protocol distinct, records the conversion pair in decision evidence, and uses
  `request_conversion` or `response_conversion` as the stage when conversion is
  the failure cause. History filters by request protocol; detail reads show both.
- A pair-declared protocol-required output-limit substitution is recorded with
  its source and remains distinct from a caller-supplied budget.
- The usage ledger keeps the requested protocol and the upstream protocol, and
  recognizes provider counters only under the upstream protocol. Reports group by
  requested protocol; a converted request's counters remain exclusive, normalized
  buckets and are not comparable across protocols.
- The persistent gateway error log keeps `protocol` and `upstream_protocol`
  distinct for a converted request.
- A probe through a converted route reports both protocols and uses a
  conversion-valid bounded request. A probe is paid-inference evidence, not
  qualification of every field, tool, or stream.
- No request body, converted payload, reasoning content, reasoning replay token,
  tool arguments, or upstream event payload is retained in ordinary history.

## Impact preview

A conversion edit, endpoint edit that removes a target, integration change that
removes eligibility, or route-protocol edit reports affected conversion pairs,
enabled routes, relayed Agent entries, and bound sessions under the existing
dry-run and impact contract. A preview has no effects and does not contact
upstream.

## Observable acceptance

1. A `responses` request for a route whose Provider declares `responses → messages`
   reaches the messages endpoint and returns a Responses-shaped stream or body.
2. The same route without the declaration is rejected before dispatch and lists
   the unavailable protocol.
3. The equivalent request protocol that is declared but not an eligible pair, has
   no native target, or chains through another conversion is rejected at save
   with the field path.
4. Direct native entries never convert; a direct selection of a converted-only
   protocol is blocked with the missing native endpoint named.
5. `responses` requests containing provider-side state are rejected before
   dispatch; no local history is reconstructed.
6. Function tool calls survive in both directions with their call IDs preserved;
   no tool result is invented.
7. Streaming ends in exactly one completed, incomplete, or failed event; stream
   failures never become success or replay.
8. Provider error status and message remain observable; locally mapped error
   classes are not invented.
9. Upstream usage remains distinguishable from the client-facing projection, and
   the ledger's counters are interpreted under the upstream protocol.
10. A valid conversion removal blocks affected retained sessions without moving
    them, and a dry run reports those effects.
11. A reasoning-enabled tool round trip returns an encoded reasoning item when
    requested and restores it from the client's next request; a missing token is
    never reconstructed, and a foreign or scope-mismatched token is rejected.
