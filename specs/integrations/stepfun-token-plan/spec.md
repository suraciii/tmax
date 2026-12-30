# StepFun Step Plan Token Plan

## Authority and scope

This contract owns domestic StepFun **Step Plan Token Plan** access from
`platform.stepfun.com`, limited to the explicit models **`step-5`**,
**`step-5-preview`**, and **`deepseek-v4.1-flash`**.
Other models, routers, audio products, international access, the historical
request-count Coding Plan, and standard pay-as-you-go API billing are outside
this contract. Public model availability does not add configured candidates.

The [shared integration contract](../spec.md) owns qualification, finite
operations, and [client identity](../spec.md#client-and-conversation-identity).
[Product authentication](../../product/spec.md#providers-and-authentication),
[endpoint resolution](../spec.md#endpoint-resolution), and
[selection and continuity](../../model-routing/spec.md#selection-and-continuity)
remain authoritative. The known integration `stepfun-token-plan` is
registered. It declares one fixed domestic map with the three protocol mappings
below and authentication method `api-key`. The models.dev
metadata id `stepfun-step-plan` resolves to this integration. Registration
adds no account, subscription, quota, or rule-input acquisition beyond the
qualified read below.

## Authentication and product selection

| Condition | Required behavior |
| --- | --- |
| Credential source | Use the user-supplied API key from the [StepFun platform key page](https://platform.stepfun.com/interface-key). Website sign-in to obtain it is not inference login authentication. |
| Entitlement | An API key authenticates access; an effective Token Plan subscription, available allowance, and selected-model permission remain separate prerequisites under the [official Pi guide](https://platform.stepfun.com/docs/zh/guides/developer/integrations/pi.md). Key syntax or a catalog entry must not prove them. |
| Refresh and replacement | API keys have no OAuth refresh owner. A revoked/missing key requires explicit replacement. tmax must not import Step Code login tokens or create upstream keys. |
| Account identity | Account/project identity may remain unknown without a qualified source. A local provider ID, key fingerprint, or successful model request is not verified ownership. Independently selectable authorizations remain separate providers. |
| Selected billing product | Use the dedicated Step Plan route. A common API-key console does not make PAYG and Token Plan interchangeable or establish a plan-only key format. |

The [overview](https://platform.stepfun.com/docs/zh/step-plan/overview.md)
distinguishes monthly Token Plan Credit from the discontinued-new-sales
request-count Coding Plan. It also separates plan-path consumption from standard
API billing. Neither authentication failure, exhaustion, nor a transport error
authorizes fallback to the standard `/v1` API, another account, or another model.

## Domestic endpoints and finite operations

The [reasoning integration guide](https://platform.stepfun.com/docs/zh/step-plan/integrations/reasoning-api.md)
establishes one domestic endpoint set. The known `stepfun-token-plan`
integration resolves these source-qualified requirements as one fixed protocol
map. Direct and gateway routes must use the same product/protocol destination.

| Protocol | Exact base | Operation beneath base | Authentication and transport |
| --- | --- | --- | --- |
| `chat-completions` | `https://api.stepfun.com/step_plan/v1` | `POST /chat/completions` | Selected API key in `Authorization: Bearer`; HTTP with SSE for streaming. |
| `responses` | `https://api.stepfun.com/step_plan/v1` | `POST /responses` | Selected API key in `Authorization: Bearer`; HTTP with SSE for streaming. |
| `messages` | `https://api.stepfun.com/step_plan` | `POST /v1/messages` | Official Anthropic SDK `api_key` setup uses native key authentication; the [Messages reference](https://platform.stepfun.com/docs/zh/api-reference/chat/messages-create.md) also shows Bearer examples. Qualify the actual native convention; HTTP with SSE for streaming. |

Messages must use the base without an extra `/v1`; the native SDK appends
`/v1/messages`. Chat Completions and Responses must retain the `/step_plan/v1`
base; the native operations append `/chat/completions` and `/responses`
respectively. The
[OpenCode guide](https://platform.stepfun.com/docs/zh/guides/developer/integrations/open-code.md)
warns that its built-in default `/v1` route is PAYG and needs a plan-specific
override. A provider name must not hide that destination difference.

Responses uses the qualified `/step_plan/v1/responses` operation on the same
Step Plan product and API-key authorization. It is a native upstream operation,
not a local conversion. The [Responses to Messages contract](../../protocol-conversion/responses-messages/spec.md)
does not apply to StepFun's native Responses path. Native reasoning controls and
values are model- and protocol-specific under the evidence below; a declared
operation alone does not establish thinking, summary, encrypted reasoning, or
tool-replay behavior.

The [finite query-selector contract](../spec.md#supported-operations-and-resource-identity)
applies to Messages creation: no query or the sole exact `beta=true` selector,
preserved unchanged, not arbitrary query passthrough. Pi **1.2.0** uses
`client.beta.messages.create`; Anthropic TypeScript SDK **0.129.0**
[source](https://github.com/anthropics/anthropic-sdk-typescript/blob/sdk-v0.129.0/src/resources/beta/messages/messages.ts)
uses `POST /v1/messages?beta=true`. That selector does not qualify every upstream
beta feature. The actual Step route and native beta headers/features require
separate provider runtime qualification.

Each request must select one of the qualified models `step-5`,
`step-5-preview`, or `deepseek-v4.1-flash`. No model-discovery,
identity, balance, history, ID-only resource, file, batch, background,
WebSocket, or audio operation is declared by this contract. A public API path,
response ID, or permission for one operation must not widen this set. The
declared quota operation is the plan usage read in the evidence section below;
it is read-only, bounded, and display-only.

The [Step 5 model guide](https://platform.stepfun.com/docs/zh/guides/models/step-5.md)
documents a 1M-token context, up to 64K output tokens, text/image/video input,
SSE, function tools, and five reasoning levels. The
[DeepSeek V4.1 Flash model guide](https://platform.stepfun.com/docs/zh/guides/models/deepseek-v4-1-flash.md)
documents a 1M-token context, up to 384K output tokens, text/image/video input,
Chat Completions, Messages, and Responses support, and its Step Plan monthly
Credit cap. Actual native capabilities and plan permission still require
qualification. A model output limit is not a per-request generation budget.
Messages requires positive `max_tokens`; request parameters remain native under
[the shared parameter contract](../../model-routing/spec.md#request-parameters).

The model guides and [Messages reference](https://platform.stepfun.com/docs/zh/api-reference/chat/messages-create.md)
document model-specific reasoning controls: Step 5 supports `low`, `medium`,
`high`, `xhigh`, and `max`; DeepSeek V4.1 Flash supports `none`, `low`, `high`,
and `max` (with `none` disabling thinking). Chat Completions uses
`reasoning_effort`, Messages uses `output_config.effort`, and Responses uses
`reasoning.effort`. A reasoning-capable model does not prove that a native
client's thinking form, disabled mode, or budget mapping has those semantics.
Qualify the actual native controls without silently rewriting them or changing
model capability metadata to force compatibility.

## Client identity and native scope

| Source or condition | Required boundary |
| --- | --- |
| [Official Pi setup](https://platform.stepfun.com/docs/zh/guides/developer/integrations/pi.md) | Documents pi **0.87.1**, a custom Messages provider, active agent-directory configuration, and effective native key precedence. That version evidence does not certify pi 1.2.0 or every gateway. |
| [OpenCode setup](https://platform.stepfun.com/docs/zh/guides/developer/integrations/open-code.md) and [Hermes setup](https://platform.stepfun.com/docs/zh/guides/developer/integrations/hermes-agent.md) | Establish provider-documented client scenarios and plan routing, not verified tmax native adapters. Resolve the actual version, active profile/server scope, and authorization. |
| User-Agent and native session headers | The consulted official plan/API/client sources specify no required recognized User-Agent literal or special conversation header. This is an evidence limit, not proof that runtime restrictions cannot exist. Preserve the real qualified native identity; do not impersonate a supported tool. |
| Main, tool-result, continuation, and auxiliary requests | Retain the selected plan authorization and endpoint, truthful native client identity, and genuine native conversation/parent-subsession semantics. Do not substitute a static provider-wide ID. |
| Direct versus local gateway | Qualify separately. A working native configuration does not certify a relay, and concrete full-history tool turns do not establish dynamic-alias session identity. |

Native field paths and authentication precedence follow the
[versioned Agent references](../../../docs/agents/README.md#qualification-and-evidence).
Those external schemas do not establish Step plan entitlement.

The [Step Plan agreement](https://platform.stepfun.com/docs/zh/agreement/step-plan.md),
effective 2026-05-25, limits use to the subscribing account and supported or
explicitly documented integrations. It prohibits sharing/resale and bypassing
technical limits, including misuse of proxies or token rotation. A local
single-user route must not erase those restrictions or advertise provider
approval solely because a request succeeds. Unqualified identity, scope, model,
or transport combinations must remain unavailable with the missing prerequisite
shown; changing a User-Agent is not recovery.

## Credit and quota evidence

| Source | Established meaning | Required unknowns and limits |
| --- | --- | --- |
| [Token Plan pricing](https://platform.stepfun.com/docs/zh/step-plan/pricing.md) | Credit is allocated monthly, including quarterly/yearly prepayment. Unused period Credit expires without rollover. Additional Credit has separate validity and earliest-expiry consumption order. | Credit is not raw model tokens, remaining request count, PAYG balance, or a measured account snapshot. Public tier totals do not establish this provider's plan. |
| [DeepSeek V4.1 Flash model guide](https://platform.stepfun.com/docs/zh/guides/models/deepseek-v4-1-flash.md) and [Step Plan reasoning guide](https://platform.stepfun.com/docs/zh/step-plan/integrations/reasoning-api.md) | DeepSeek V4.1 Flash is included in Step Plan; its monthly usage is capped at 10% of the plan's monthly Credit allowance. | This is a documented model-specific allowance boundary, not a measured account balance or a per-request limit. The qualified account usage read does not establish the DeepSeek cap or remaining amount. |
| [Pricing and adjustment announcement](https://platform.stepfun.com/docs/zh/announcements/step-plan-usage-adjustment.md) | Step 5 Preview has time-dependent Credit consumption; qualifying historical subscriptions can retain earlier terms. | The account's applicable terms, exact reset instant, renewal date, and completed replenishment are not inferred from a public schedule. |
| [Official Pi guide](https://platform.stepfun.com/docs/zh/guides/developer/integrations/pi.md) | Directs the user to platform usage details to reconcile model and billing source. | A website dashboard is not an API-key-authenticated query contract or permission to use browser cookies. |
| API-key current plan-quota read | A read-only route `GET https://api.stepfun.com/step_plan/v1/usage` with the existing plan API key returned HTTP 200 on 2026-10-27 with `schema_version=1`, `scope personal_account`, a provider `observed_at_ms`, a `plan` object (`state`, `family`, `name`), and `quota` with `state=known`, `allowed=true`, one `credit_buckets` entry (`type subscription`, `total 8000000000`, `remaining 7771085440`, `resets_at_ms`, `expires_at_ms`), and empty `windows`. | The endpoint and wire shape are UNDOCUMENTED: absent from both official docs indexes and unreferenced by StepFun's own first-party CLI. Only the official pricing page corroborates the semantics (monthly Credit pool, expiry without rollover, tier totals; the total matches the Pro tier's 8000M). The observed values are account-specific, not this contract's terms. |
| API-key denied plan-quota read | The same route and key returned HTTP 200 on 2026-12-09 with `schema_version=1`, `quota.state=known`, `quota.allowed=false`, `quota.reason=quota_exceeded`, empty `windows`, and one `credit_buckets` entry (`total 20000000000`, `remaining 0`, `used_percent 100`, `resets_at_ms`, `expires_at_ms`). | A denial is the provider's current answer, not proof that every Credit source is exhausted or that the subscription ended. The `reason` enum is unpublished and remains an unqualified provider value. |
| Nullable bucket timestamps | Operator report, 2026-12-10: a `credit_buckets` entry whose counters are present can carry `resets_at_ms: null` (and/or `expires_at_ms: null`); reads the same day returned millisecond values for the same route. | `null` is absent evidence: the bucket keeps its counters and shows no reset or expiry. It is never zero, an invented instant, or a shape version. A non-null timestamp must be an unsigned epoch; any other type is shape drift and fails closed. |
| Required read posture | Parse with a `schema_version`-gated allowlist that fails closed on an unexpected version or shape; bucket timestamps are nullable and a non-null value must be an unsigned epoch. Retain decimal counters exactly. Do not retain a float `used_percent`. Empty `windows` mean that no rolling window is configured, never zero remaining. Retain `allowed` and the raw `reason` whenever the provider reports them. | Do not retain account or subscription identifiers. The provider `observed_at_ms` is the observation time; local retrieval time is not provider `asOf`. No Oasis-Token or console-session fallback exists or is needed. Do not guess quota suffixes, call a generic balance/admin API, scrape website sessions, or use an unofficial collector. |
| Known denial is an observation | A `state=known`, `allowed=false` payload publishes the observed counters and raw reason, and the refresh completes. A missing or non-boolean `allowed`, an `allowed=true` payload carrying a non-null reason, or a populated `windows` array is shape drift and fails closed. | Denial must not become an observation failure, a zero inferred from an unknown state, an invented reset, or a routing veto. |
| Units, reset, and freshness | Published Credit rules and locally observed inference tokens are separate evidence. The qualified usage read supplies the selected account's observed counters only. | Credit precision, freshness/TTL, per-key coverage, and reset or exhaustion completion remain unknown. A single observed `credit_buckets` entry does not establish the bucket set, and the observed totals are not public tier terms. |

Quota inspection must show source-qualified data from the qualified usage read
with the [platform dashboard](https://platform.stepfun.com) link for
reconciliation. When that read fails or its shape changes, inspection shows
unavailable or dated data. Unknown quota must not become zero, exhaustion, a
fabricated reset, or a routing veto. A local retrieval time is not provider
`asOf`. Successful inference does not populate plan or account observations.
No provider-source quota rule input is qualified under
[the shared input boundary](../spec.md#rule-input-capabilities).

## Failures and recovery

| Condition | Observable result and recovery |
| --- | --- |
| Missing, revoked, or incorrectly selected key | Identify the effective key source/native scope. Require explicit same-product correction or replacement; no login-token import or ambient credential fallback. |
| Incorrect plan path, duplicate `/v1`, or undeclared method/query | Reject before dispatch where locally detectable. Show the exact selected protocol/base and allowed operation. Unknown, duplicate, or conflicting query selectors remain rejected. |
| Missing subscription, denied qualified model, unsupported client/feature, or provider restriction | Preserve the actual upstream distinction when available. Require plan/model permission or a supported client/configuration; do not infer a revoked key, substitute a model, or impersonate another client. |
| Provider-reported plan denial (`allowed=false`) | Publish the observed counters and keep the raw `allowed`/`reason` in the retained observation; the refresh completes and the quota card shows those counters unchanged, with no separate caption repeating the denial. Do not infer a reset, a revoked subscription, or a routing veto; recovery remains user-controlled in the platform. |
| Provider-reported exhaustion, concurrency limit, or transient capacity/network failure | Report the actual scope and available evidence. Do not invent a reset, try another key, replay silently, or change to PAYG. User-controlled recovery remains in the platform. |
| Quota acquisition unavailable or failed | Keep quota unknown or dated under its qualified source. Keep otherwise qualified inference independent from that information gap. |
| Native scope cannot isolate the selected authorization | Show the shared scope and affected targets. Block the incompatible selection rather than promise per-project account isolation. |

## Observable acceptance

- Setup exposes the Token Plan product, exact domestic plan destination,
  the qualified model scope (`step-5`, `step-5-preview`, `deepseek-v4.1-flash`),
  key source, and separate entitlement/identity unknowns.
- Direct and gateway paths report their actual native version, protocol, scope,
  authorization ownership, and independent qualification status.
- Messages creation retains the sole qualified selector when present and rejects
  undeclared selectors without dispatch. The accepted selector grants no new
  operation or beta-feature entitlement.
- Native Responses requests use only the qualified `/step_plan/v1/responses`
  operation and do not claim a local conversion, model permission, plan
  entitlement, or reasoning-content guarantee.
- Qualified streaming, tool-result, continuation, and auxiliary paths preserve
  selected plan access and truthful native identity without model/PAYG fallback.
- Inference usage cannot masquerade as remaining Credit or enable an
  unsupported quota rule input.
- The qualified plan usage read publishes one bounded display observation per
  refresh. It is not a rule input, its failure degrades to dated or unknown, and
  empty windows never report zero remaining.
- A known denial publishes one dated display observation with the provider's
  counters; the retained observation keeps the provider's raw `allowed` and
  `reason`, while the card adds no caption of its own. The reported counters
  alone state the measured share, and a denial is never rendered as a failed
  read or an unknown state.

## Evidence and implementation boundary

The linked official documentation was consulted on 2026-10-23. Official plan
rules, provider-documented native examples, versioned SDK source, and tmax
runtime evidence remain distinct under the shared support contract.

Runtime qualification must name the exact model, client version, native
reasoning controls, operation selector, transport, and direct/gateway path. A
local pre-dispatch rejection is not a provider or key rejection. A bounded
generation hook does not qualify stock native defaults or change model capacity.
Neither native-schema readiness nor a single inference pass establishes a
built-in StepFun integration, account ownership, or plan-quota support.

On 2026-10-23, one bounded runtime qualification used pi **1.2.0**, Anthropic
SDK **0.129.0**, tmax custom Messages forwarding with `beta=true`, and exact
`step-5-preview`. Streaming, one tool-result round trip, and one continuation
succeeded. Effective catalog metadata reached the native model without
capability overrides. A documented request-budget hook changed only existing
`max_tokens` to 512; stock-default generation budgets remain unqualified.
Native `thinking.type=disabled` was forwarded unchanged and accepted, but this
does not prove that upstream reasoning was disabled or that other effort
controls work. No other model/protocol, full capability suite, or account-wide
billing fact is qualified by that result.

On 2026-12-30, bounded direct upstream probes with the existing plan API keys
used the plan `GET /step_plan/v1/models` discovery route and native
`POST /step_plan/v1/responses` for `deepseek-v4.1-flash` and `step-5`.
Non-streaming requests with `max_output_tokens: 128` returned HTTP 200 and
`completed`; for `deepseek-v4.1-flash`, streaming Responses SSE and the
documented `none`, `low`, `high`, and `max` reasoning effort values also returned
HTTP 200 and `completed`. `xhigh` also returned HTTP 200 and `completed` in those
probes, but it is not in the model guide's documented value set and remains
probe-only. The plan models response advertised `responses` among the supported
protocols for both models and advertised `max_input_tokens: 1,024,000` and
`max_output_tokens: 64,000` for `deepseek-v4.1-flash`, which differs from the
model guide's documented 1M context and 384K output maximum; neither value is a
per-request generation budget. These direct probes establish upstream
availability only; they do not qualify a tmax Agent, tool-call, continuation,
streaming gateway path, or multi-account behavior. A subsequent bounded gateway
`POST /v1/responses` request through the `deepseek-v4.1-flash` alias returned
HTTP 200, `completed`, and selected `stepfun/deepseek-v4.1-flash`; it qualifies
only that stateless gateway request. The plan models route and Responses
operation are not documented as qualified SDK/client surfaces by that result;
actual model permission and account ownership remain separate.

One bounded read-only plan usage GET was performed on 2026-10-27 with the
existing plan API key. It returned HTTP 200 and the shape recorded above. This
qualifies no model, protocol, or inference capability, no account identity, and
no schema version beyond the observed one. The endpoint remains undocumented;
a representation change or failure must degrade to dated or unknown, not zero.
