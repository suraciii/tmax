# Model selection and priority rules

This specification owns model-catalog integration, concrete model references,
model aliases, priority-rule evaluation, and selection continuity.
[Input values and acquisition](inputs/spec.md#input-values-and-acquisition) owns
the facts used by quota and reset rules. [Product](../product/spec.md) owns
provider instances, Agent provider configuration, the model gateway, and security. Shared terms are in
[CONTEXT.md](../../CONTEXT.md).
This is the routing acceptance contract; runtime evidence remains scoped to the
specific snapshot, native client, operation, and provider authorization exercised.

The [configuration contract](../configuration/spec.md) owns private persistence of
these rules and supplies a [complete example](../configuration/example.toml).
Callers manage providers, models, priorities, schedules, named quota/reset
rules, explicit alias candidates, and target selections through explicit CLI
arguments; they need not author TOML, JSON, or YAML documents. Management changes follow the
[CLI dry-run and execution contract](../cli/spec.md#dry-run-and-execution):
optional `--dry-run` assesses current effects without mutation, reservation,
secret reads, login, or upstream calls. Actual execution checks current inputs
and rejects conflicting changes during the operation before overwrite. Each
separate call recomputes from current state; no prior preview is required.

## Model catalog

tmax must use [models.dev/api.json](https://models.dev/api.json) as its shared
default metadata directory. During setup, the user selects a catalog provider as
the baseline for a local provider's service and model metadata, then overrides
only the supported fields that differ. Several instances may select the same
entry. The selection is independent of the local provider ID: renaming deepseek-2
to work must not change its deepseek metadata source. Custom services absent from
the directory remain configurable through explicit local definitions.

The JSON's top-level provider keys and provider `id` identify catalog entries,
not configured accounts. Each entry's `models` map supplies provider-local model
IDs and metadata. The exact upstream model ID, not its display `name` or optional
`canonical_model_id`, forms the suffix in a qualified local model name. Canonical
identity may relate models for display; it must not merge models or choose an
upstream model ID across providers.

The selected entry supplies defaults using the following source fields where present:

| Source metadata | Use in tmax |
| --- | --- |
| Provider `name`, `doc` | Display name and documentation link, with explicit local overrides |
| Provider `api` | Source-labeled endpoint guidance only; never an inferred protocol base or inherited endpoint setting |
| Provider `env` | Suggested credential-reference names; never credentials or automatic environment access |
| Provider `npm` | Integration-selection evidence, not an instruction to install or execute a package |
| Model `name`, `description`, `family`, release fields | Model description and grouping metadata |
| Model `limit`, `modalities`, `tool_call`, `reasoning`, `reasoning_options`, `temperature` | Declared limits and capability metadata, mapped only where the integration supports them |
| Model `cost` | Reference pricing, retaining source and known units rather than inventing a bill or tariff schedule |

Effective metadata has two layers: explicit instance-local overrides take precedence
over the selected catalog baseline; an absent field in both remains unknown. The
user may override supported provider fields and individual-model metadata. Save the
catalog reference and explicit differences, not a complete copy of inherited values.
Overrides must not mutate the shared catalog or another instance using it.

Merge object fields recursively by key; replace arrays as complete values rather
than concatenating them. For example, overriding `limit.output` preserves inherited
`limit.context`, while overriding `modalities.input` replaces that list and preserves
`modalities.output`. Valid explicit `false`, `0`, and empty arrays must not be treated
as absent. Validate each field's type and constraints. Removing an override restores
inheritance; an explicit value equal to the current default still remains an override.
Do not infer reset behavior from a false-like value.

The user must see catalog values, overrides, effective values, and provenance in
CLI and Web. Provider/model identity fields are not ordinary metadata overrides:
changing a source entry, local provider ID, or upstream model ID must use the
corresponding explicit configuration operation and show affected references.
The catalog reference and canonical model identity must never replace local IDs.

Provider integration, custom endpoints, authentication, optional subscription
data, enabled-model selection, priorities, schedules, input declarations,
priority rules, and model effort maps are local settings, not inherited from models.dev.
Endpoint consumers use the
[integration resolver](../integrations/spec.md#endpoint-resolution), not metadata
override merging. Two instances sharing an `env` suggestion must still choose
their own credential or secret reference; the suggestion must not silently
select one shared key.

Upstream discovery and official documentation may validate metadata or suggest a
change. Applying that change must be explicit local configuration, not an invisible
third precedence layer. Additional upstream models may be registered explicitly;
an inference request must not register an unknown model implicitly. Catalog
models do not become enabled or published merely because they are listed.

A catalog entry or capability override is not proof of credential validity,
entitlement, native protocol compatibility, or tmax integration support. Missing
fields remain unknown. Overrides declare configuration intent, not verified
support. Subscription quotas, renewal details, and time-dependent tariffs require
their own provider evidence or explicit user input.

The catalog is shared reference data, not another user-managed provider resource.
Fetch it without upstream credentials and show its source and retrieval time.
Use the last successfully validated snapshot when a refresh fails, marking it
stale; without a snapshot, expose unavailability and permit explicit configuration.
Catalog retrieval must not be on the inference request path. A missing directory
entry must not silently delete an already configured provider or model; retain
the local configuration and show that the catalog reference is missing.
Catalog traffic follows the
[outbound network policy](../product/spec.md#outbound-network-policy) and
[transport deadlines](../product/spec.md#transport-deadlines).

Downloading directory updates and applying changed defaults are distinct actions.
Effective metadata uses an accepted snapshot, not a live network response.
Applying changed model capabilities or limits must report effects on providers,
routes, and agent settings, including mapped input coverage and alias effort
intersections. Revalidate every model-map target and fixed candidate effort
against the proposed effective declarations after overrides; reject incompatible
adoption without dropping mappings or fixed values. Optional `--dry-run` exposes
those effects without applying them. A changed catalog `api` value remains endpoint guidance.
Accepting that guidance requires an explicit provider integration/endpoint change
under the integration resolver, with impact reporting for credential
destinations, routes, retained sessions, and native agent settings. It is not an
inherited catalog-default update.

A catalog refresh must never silently redirect credentials or change an
established session's destination. Changing the selected metadata source uses an
explicit operation with the same impact reporting and current validation of
existing overrides and model references.

Refresh must preserve local IDs, integration, custom endpoints, authentication,
subscription information, overrides, enabled models, priorities, effort maps,
schedules, input declarations, and priority rules. New directory entries are
suggestions, not automatically enabled route candidates. The `api`, `env`, and
`npm` metadata must not redirect existing credentials, read secrets, install
packages, or execute code merely because they appear in the directory.

## Request parameters

Native agent configuration and requests own inference parameter values, except
for explicit model effort maps and an explicitly configured
[alias candidate](../../CONTEXT.md)'s fixed reasoning effort below. Applying
native provider entries preserves native sampling, reasoning, and output-budget
preferences. There is no provider-, concrete-model-, or agent-level
request-default or arbitrary request-override facility.

Catalog `temperature = true` declares parameter support, not a numeric temperature.
`reasoning_options` describes available controls, not a selected effort or mode.
`limit.output` describes capacity, not a request output budget. Neither catalog
metadata nor local metadata overrides choose, inject, cap, replace, or remove
request values. A request's output budget (`max_tokens`, `max_output_tokens`,
`max_completion_tokens`) is forwarded unchanged; the gateway never compares it
with declared limits or candidates' capacity, and the upstream clamps or rejects
it with its own error. One exception belongs to a declared
[conversion pair](../protocol-conversion/spec.md): when the target protocol
requires an output limit that the caller omitted, the pair may write the selected
model's declared output capacity as a recorded protocol-required structural
value. A supplied value is never compared, capped, or replaced. Capability
projection writes the same control declarations into the native agent's own
selector fields under the
[shared agent boundary](../integrations/spec.md#agent-boundaries). It sets no
default effort, level, budget, or thinking flag, and the native tool keeps
ownership of thinking enablement, its request preferences, and any default the
user did not explicitly select in tmax.

### Model effort mapping and resolution

The [model effort map](../configuration/spec.md#model-effort-maps) is a
request-protocol-scoped, single-step caller-input to upstream-value dictionary.
It applies inside the gateway for both concrete models and selected alias
candidates, never inside a direct native entry. Explicit mappings can name
user-selected correspondences; the gateway does not infer equivalent quality,
clamp to a nearby level, or translate thinking toggles or budgets.

When a [protocol conversion](../protocol-conversion/spec.md) serves the request
protocol, the map still keys on the request protocol and resolves before the
conversion. The pair contract names the upstream control that receives the
resolved value; the map does not become a cross-protocol key dictionary. A
request whose own protocol is Messages has no configured effort map.

Resolve effort only on the selected backend, in this precedence order:

1. An alias candidate's fixed effort supplies the upstream value, without applying
   a model map, even if the caller omitted effort.
2. Otherwise, map a supplied caller-facing input if an explicit model entry exists.
3. Otherwise, preserve the input unchanged (identity); omission stays omitted.

Configured mapped and fixed targets require positive effective effort
declarations at save time; at request time no resolved or supplied value is
compared with declared metadata. Map targets are actual upstream values, never
another dictionary key to resolve.
Removing a map restores identity; it does not disable that input. Only serialize
the selected native effort field when a fixed or mapped value supplies or changes
it; preserve unrelated, unknown, and omitted fields.

### Fixed candidate reasoning effort

The [alias configuration](../configuration/spec.md#model-aliases) may assign one
fixed effort to an exact concrete candidate. The same model may use different
fixed efforts under different aliases. This is distinct from a model input map;
there is no alias-wide fallback, implicit candidate enrollment, or universal
effort vocabulary.

| Condition | Observable behavior |
| --- | --- |
| No fixed effort for this candidate | Apply its explicit model map to a supplied input, otherwise preserve identity or omission. Preserve all other parameters, including explicit zero and false. Upstream defaults retain their native meaning. |
| Configured candidate effort | Resolve to the configured upstream value after backend selection, including retained-session checks; do not apply a model map to it. Serialize only the selected candidate's value at dispatch. |
| Capability declaration | Require an effective `reasoning_options` entry with `type = "effort"` and explicit `values` containing the exact configured value; effective `reasoning = false` rejects it. `reasoning = true`, absent values, and toggle-only controls are not effort declarations. |
| Save, dry-run, reload/start, or catalog adoption | Validate against the corresponding accepted or proposed effective metadata, honoring explicit model metadata overrides. Reject an unsupported choice before credential provisioning or native sign-in/out effects, without saving it or adopting incompatible catalog metadata. No live inference qualification is required or inferred. |
| Other controls | Do not inject thinking toggles, reasoning budgets, sampling, output limits, or arbitrary fields. Preserve unknown native extensions. |
| Conflicting thinking toggle | Forward it unchanged beside the resolved effort. The upstream decides whether the combination is acceptable; do not silently enable thinking or discard the toggle. |
| Retained session | Use its unchanged destination and the current admission snapshot's configured effort. Effort edits do not rerank, replay, or rewrite its original selection evidence. A request never moves or fails because of declared capabilities. |

| Native protocol | Effort field and preservation boundary |
| --- | --- |
| Chat Completions | `reasoning_effort`; a present non-string effort is forwarded unchanged unless a fixed candidate value replaces it. Preserve all unrelated fields. |
| Responses | `reasoning.effort`; a present non-string effort is forwarded unchanged unless fixed candidate effort replaces it. Preserve other members of `reasoning`. A nonobject, nonnull `reasoning` value is left untouched, even when a fixed effort exists. |
| Messages | Configured model maps and candidate effort are unsupported and rejected explicitly; do not translate a thinking budget/toggle or assume a provider's effort encoding. Unconfigured requests retain existing forwarding behavior. A conversion whose request protocol is Chat Completions or Responses resolves effort on that request protocol and writes the pair-defined upstream control; it does not make Messages a map protocol. |

### Backend-stable effort resolution

The gateway forwards requests; it does not police their content. Candidate
exclusion is limited to configuration state (a disabled provider, model, or
alias), missing authorization, an unsupported protocol endpoint, a provider
already attempted by alias fallback, native client-identity requirements, and
observed availability under its own scoped, as-of evidence rules
([selection and continuity](#selection-and-continuity)). No observation establishes
exhaustion beyond its qualified instant or window. Declared limits, capabilities,
parameters, and effort values never exclude a candidate and never reject a
request: an undeclared or otherwise unknown value is forwarded unchanged, and
the upstream answers with its own truthful error. **Effort resolution happens only on the selected
backend**, so changing effort never reranks, retries, downgrades, or moves an
existing conversation. Existing bindings and their original decision evidence
are unaffected by request content.

Diagnostics distinguish caller input, upstream value, source (`fixed`, `map`,
`identity`, or `omitted`), and selected backend under the
[diagnostics contract](../diagnostics/spec.md#minimal-request-record).
Unknown native extension fields remain opaque and preserved; their presence does
not authorize an undeclared method/path under the
[operation contract](../integrations/spec.md#supported-operations-and-resource-identity).
Protocol-correct model resolution, explicit model effort mapping or candidate
effort, authorized authentication/header handling, and a declared
[protocol conversion](../protocol-conversion/spec.md) pair remain the permitted
forwarding transformations under the [product contract](../product/spec.md#model-gateway).

## Model settings

Each Model is a child of one Provider, with a stable local identity and exact
upstream model ID unique within that provider's namespace. Its public reference
is `provider-id/model-id`; no cross-provider Model entity is introduced. Multiple
native protocols may serve that Model with different capabilities and limits;
protocol is not another component of identity. A declared conversion may add a
served protocol, but it adds no native capability, model identity, or per-protocol
Model. Priority settings belong to the Model and survive catalog refresh.
Different providers expose distinct Models with independent settings even when
their account or catalog entry matches. Choosing a Model also chooses its
provider's authorization.

Model IDs and capability metadata follow the catalog and evidence rules above.
Discovery must not guess IDs or overwrite user-assigned priorities.


Each model must have an integer base priority, optional calendar overrides,
and an optional ordered list of named [priority rules](#priority-rules). Higher
priority means preferred, not a traffic weight or a lower measured price.
Zero and negative priorities do not make a candidate ineligible; disabling is a
separate action. The initial base priority is zero. Priorities compare only
among the requested alias's explicit candidates and never add another model to
that list.

Candidate edits, priority changes, and disable/remove actions must report
which model aliases, Agent selections, and bound sessions they affect; optional
`--dry-run` previews those effects. Distinguish new-selection changes from
activation that blocks existing sessions under the
[continuity rules](#selection-and-continuity). Priority belongs to the model;
model aliases must not introduce a second override hierarchy.

## Qualified model names

Concrete model references and their full display names must use
`provider-id/model-id`. The prefix is the local, custom provider-instance ID, not
the catalog-provider ID, vendor name, display label, or adapter type. The suffix
is the exact ID exposed by that instance's upstream, not a marketing name.

Provider IDs must be nonempty and contain neither `/` nor whitespace. Parsing
must split on the first `/` only. The remaining model ID must be nonempty and
must retain its exact case and any additional `/` characters. References must
not be case-folded, URL-decoded, or normalized as filesystem paths. Lookup must
match an existing configured provider and its registered model exactly.
Bare model IDs, unknown providers, and unknown models must not trigger a search
across other sources or implicit upstream discovery.

Management model pickers, candidate lists, selection previews, and request
metadata must show the qualified name. A friendly label may accompany it but
must not replace instance identity. Known upstream account identity and selected
protocol appear as details. deepseek/model and deepseek-2/model are distinct
models; they must not collapse because their catalog source or model ID matches.

Only the model-ID component is sent upstream as the model identifier; the
provider prefix selects configuration locally. A qualified name is not an
inference endpoint or a bypass for model enablement or shared gateway-key checks.
Stored references must resolve to the stable model identity; display-label
edits must not retarget them. Provider-ID renames follow the product's reference-update rule.

## Priority rules

A model's `priority_rules` list expresses finite quota or reset predicates.
Its order is the user's explicit first-match order, not a numeric ranking of
rules. An absent list is empty. The [priority-rule schema](../configuration/spec.md#priority-rule-fields)
owns the persisted field types and defaults. The [rule commands](../cli/models/rules/spec.md#model-priority-rules)
own explicit management and result syntax. There is no expression language,
script, inferred optimization, or additional priority hierarchy on a model alias,
Agent, or project.

Each rule has a model-local immutable `id`. Replacing its definition or
moving it preserves that ID; removing and adding a rule expresses new intent.
The rule's `input` names a declared channel under the model's own provider.
Its quota or reset kind comes from that declaration, not a separate rule setting.
The declaration's explicit model coverage must contain the model's exact
registered upstream model ID. A reference must not resolve through a catalog
provider, another local provider, a similar model name, or upstream discovery.

Every reference must validate even when its rule is disabled. A missing
declaration, invalid fields for the derived kind, or missing model coverage is a
configuration error, not a runtime unknown value. Removing an input or changing
its definition must reject if it would leave dependent rules invalid.
Removing a model must also resolve input-coverage references; removing a rule
does not implicitly edit its input. Provider-ID renames preserve provider
identity and update displays/references without assigning another provider's facts.

The rule's `priority` is a replacement score. `reset_within_seconds` is the
user's positive horizon, not a deadline inferred by tmax. A quota rule requires
the user's `remaining_at_least_percent` threshold; a reset rule forbids it.
There is no implicit threshold or horizon. Source acquisition, exact normalized
values, freshness, current-head replacement, and invalidation are defined only by
[Input values and acquisition](inputs/spec.md#input-values-and-acquisition).
Manual inputs remain manual; a rule match does not verify provider evidence.

A rule may have one optional `time_window` gate. It uses the calendar selector,
local-time window, and effective date fields defined by
[Time rules](#time-rules), but has no priority of its own. A rule without a gate
has no calendar restriction. A present gate must be complete and valid, and the
model must have an explicit saved time zone. This finite conjunction lets a
user require both a quota/reset condition and a known cheaper period; it does
not introduce arbitrary boolean expressions or another calendar priority.

### Rule evaluation and explanation

Use the common instant `T` and immutable declaration/input-head snapshot captured
for the [selection](#selection-and-continuity). Derive each rule's kind from that
same captured declaration, never from another view or a later edit. Compare
absolute instants, not local calendar dates or rounded whole seconds. An input
is applicable only within its declared provider identity/authorization generation,
declaration revision, kind, scope, and explicit model coverage. Its normalized
value must satisfy `observed_at <= T < valid_until`. Use
[Validity and applicability](inputs/spec.md#validity-and-applicability), including
its first-applicable unavailable reason, without changing reason precedence,
extending validity, or substituting a different channel.

For an applicable value, let `delta = reset_at - T`. Both rule kinds require
`0 < delta <= reset_within_seconds`. A quota rule also requires the remaining
allowance to meet `remaining_at_least_percent`, using the value's one normalized
representation:

- For an exact decimal-string `remaining_percent`, require
  `remaining_percent >= remaining_at_least_percent`.
- For exact decimal-string `remaining` and `total` in the same documented
  `unit` and quota window, require
  `100 * remaining >= remaining_at_least_percent * total`.
  The input contract requires `0 <= remaining <= total` and `total > 0`.
  Do not divide or manufacture a rounded percentage; a recurring ratio is
  still evaluable by this comparison.

For example, a held value with `remaining = "1"` and `total = "3"` in one
documented unit meets threshold `"33.33"` and does not meet `"33.34"`.
Its explanation retains the counters and threshold, not a fabricated percentage.

Use exact nonnegative decimal values, not binary floating-point approximations
or rounded display values. Do not substitute unknown with zero or compare
incompatible units, windows, or an unknown denominator. The horizon's upper
bound and the quota threshold are inclusive. At `T = valid_until` the fact is
unavailable. Effective expiry is capped at `reset_at` by the input contract, so
at `T = reset_at` the old fact is unavailable, not evidence that a reset occurred.

Inspect rules in configured array order. Assign exactly one outcome to each
rule, using the following stages in order:

| Stage | Outcome and meaning |
| --- | --- |
| The rule is disabled | `disabled`; do not evaluate its input or predicates, even if an earlier rule matched. |
| An earlier enabled rule matched | `shadowed`; name that winning rule and do not evaluate this later enabled rule. A larger replacement priority does not override first-match order. |
| A present `time_window` does not contain `T` in the model's saved zone | `false`, with reason `outside_time_window`; do not evaluate the input. A missing gate passes this stage. |
| The captured input is not applicable at `T` | `unknown`; use the input authority's first unavailable `reason_code` and relevant revisions. Missing/cleared, expired, not-yet-observed, superseded, and mismatched facts must not become a false predicate or known zero. |
| `delta` exceeds `reset_within_seconds` | `false`, with reason `reset_outside_window`. |
| For a quota rule, the exact quota comparison fails | `false`, with reason `remaining_below_threshold`. This stage follows the horizon check when both fail. |
| All required predicates hold | `matched`; use this rule's replacement priority and mark later enabled rules shadowed. |

A false, unknown, or disabled rule does not stop evaluation. The first matched
signal rule replaces the model's score, including any currently matching
calendar score. Scores never add. If no signal rule matches, use the unchanged
calendar fallback: matching date-specific rule, then matching weekly rule, then
base priority. Calendar schedule overlap validation still applies even when a
signal rule could take precedence. Overlapping signal gates are valid and use
their rules' explicit array order, not date-over-weekly precedence. A daytime
calendar preference cannot suppress a matching signal rule; restrict that rule's
`time_window`, disable it, or change its other predicates when that is the user's
intent.

Detailed explanation must show configured order, each rule's ID, captured derived
kind and definition, outcome, controlled reason, and winning/shadowing ID where
applicable. For an evaluated time gate, show its actual result, saved zone, and UTC offset.
Show the input reference, declaration/head revisions or explicit absence,
applicability, and normalized scalar basis for each attempted input evaluation.
A disabled, shadowed, or outside-time-window rule must not acquire invented
input-predicate results. Show the calendar/base
fallback basis, whether a matched signal superseded it, and the final effective
priority. The [CLI priority-evaluation contract](../cli/models/rules/spec.md#priority-evaluation-data)
owns serialized evaluation detail.
Historical evidence must obey the [diagnostic allowlist](../diagnostics/spec.md#minimal-request-record).

An unknown input deactivates only dependent priority rules. A failed acquisition
alone does not make an existing applicable head unknown or extend its expiry.
Neither condition changes the model's enablement, candidate membership,
or authorization. A manual quota value, a reset announcement, or the act of
matching a rule must not create quota-exhaustion exclusions, verify recovery, or
authorize replay.

## Time rules

A model with a nonempty `schedule` or any signal-rule `time_window` must
record an explicit IANA time zone. Setup may suggest the local zone, but a later
host time-zone change must not change a saved zone. Evaluate the common
request-admission instant in that zone.

A weekly schedule rule must specify weekdays and a replacement priority. Omitting
both local times selects the entire day; a timed window requires both start and
end. Intervals include the start and exclude the end. A cross-midnight interval
belongs to its starting weekday. Equal start and end times are invalid. Multiple
windows per day must be supported.

Date-specific rules must support explicit dates and full-day or timed priority
overrides for holidays and exceptional pricing. A timed cross-midnight date rule
belongs to its starting date. For calendar schedule entries, overlap precedence
is date-specific rule, then weekly rule, then base priority. A calendar rule
replaces the score; scores do not add. Two overlapping schedule rules at the same
precedence are invalid for a model, even when their scores match. Validation
must account for cross-midnight spillover.

A rule may have an effective start date and exclusive end date at local midnight
in its saved zone. These bounds clip matching intervals, including overnight ones.
After expiry, selection uses another matching rule or the base priority. Invalid
zones, invalid ranges, and conflicting rules must be rejected before activation.
Daylight-saving gaps contain no instants; a repeated local time matches the rule
in both occurrences.

A signal rule's optional `time_window` uses exactly the same weekday/date
membership, interval boundaries, overnight attribution, effective date clipping,
and daylight-saving matching semantics. Its fields contain no replacement
priority. Calendar priority precedence and overlap rejection do not reorder or
reject overlapping gates in the ordered signal-rule list.

A holiday must be an explicitly maintained date override, not inferred from the
host locale or a guessed business-day calendar. The product must show the source
and retrieval time of any provider pricing reference separately from user-entered
priorities. A stale pricing reference must remain visible; it must not silently
rewrite priorities or stop otherwise valid inference.

## Concrete model access

A concrete model can be mapped into an agent's native provider configuration
through a direct entry using its
[resolved protocol endpoint](../integrations/spec.md#endpoint-resolution),
qualified metadata, and supported credential handoff. The entry references one
tmax provider and selects its exact upstream model ID, without a
redundant provider prefix. It does not require a model alias, a separately
managed single-candidate route, or a tmax inference listener.
A direct entry uses only a native endpoint; a protocol a Provider serves only
through [protocol conversion](../protocol-conversion/spec.md) is not a native
entry destination.

A target with no selected models or default remains valid but incomplete for
native model application. Qualified native authentication may still proceed
through that target. The
[agent target contract](../configuration/spec.md#agent-targets) owns incremental
setup, provider-qualified defaults/roles, provider replacement, and application
prerequisites. One target may contain both direct and relayed native entries;
neither is a target-wide operating mode.

The independent model gateway derives concrete mappings from enabled
provider/model definitions and the provider's served protocols under
[endpoint resolution](../integrations/spec.md#endpoint-resolution) and
[protocol conversion](../protocol-conversion/spec.md). The public ID is the
model's qualified `provider-id/model-id`; requesting it fixes that model and its
upstream authorization. Do not create a redundant route or `gateway.models`
resource. Every holder of the current shared gateway key uses this same
publication list, regardless of Agent registration, native selections, or
defaults. A disabled, unavailable, incompatible, or unknown model must fail
rather than search another provider, enroll a catalog model, or create
configuration from a request.

## Model aliases

| Property | Contract |
| --- | --- |
| Public identity | Exact user-defined route name; it need not equal a catalog model ID or candidate's upstream model ID and is not combined with a protocol. |
| Declared protocols | Required nonempty set from `chat-completions`, `responses`, and `messages`; each must be served by every candidate natively or through that candidate's Provider conversion. The candidate list and policy apply to every declared protocol. |
| Meaning | Named configuration referencing one or more existing provider-owned Models, not a new trained model, proof of identical weights or release versions, or a protocol conversion resource. |
| Definition | One shared [model-alias declaration](../configuration/spec.md#model-aliases) per route name, managed by [`model alias` commands](../cli/models/aliases/spec.md#model-alias-commands); no separate mapping, route, publication, or account-pool resource. |

Each alias must declare one or more served protocols and explicitly list one or
more registered qualified concrete model names. The list must be nonempty and
unique. Candidates must not be bare provider IDs or other model aliases. A
one-candidate alias is allowed for a chosen public name, but an alias is never
required to use a concrete model. The route name alone is the identity, so one
name cannot select different candidates for different protocols.
Every candidate must publish every declared protocol natively or through its
Provider's declared conversion. A route that declares a protocol a candidate does
not serve is invalid configuration. A candidate may publish protocols the route
does not declare: capability is not publication.
Each candidate is a Model reference plus alias-local settings, with no independent
identity or lifecycle. It may select a fixed reasoning effort under
[Request parameters](#request-parameters); changing that setting does not create
another Model or change the referenced Model's shared capabilities or priority.


Names match exactly: `L0` is distinct from `l0`. Names such as `L0`, `L1`, and
`coding` have no built-in classification, rank, preset, or membership behavior.
The caller chooses every candidate; matching model names, catalog metadata,
provider plans, or priority scores must not infer membership.

Adding a model or provider does not enroll it in an existing alias. Priority,
schedule, and rule changes do not edit candidate lists. An unavailable candidate
must not expand selection to an unconfigured model. Explicit candidate edits
report affected definitions and bound sessions under the continuity rules.

Priorities, schedules, and ordered priority rules remain user-wide, not
overridden per Agent, project, or model alias. A route's declared protocols share
one candidate list, one continuity policy, and one optional fallback.
Non-effort compatibility and upstream authorization filter candidate eligibility,
not preference scores; effort follows post-selection validation under
[Request parameters](#request-parameters). There are no per-client model
permissions.
Equal-priority primary/standby behavior and all priority evaluation use the
existing model settings, not another scenario-specific rule system.

Each alias definition owns optional `continuity = "session" | "stateless"`,
defaulting to `session`, for all callers and every declared protocol. Native
provider entries, model selections, defaults, and roles cannot override it. Shared
policy does not make different conversations share a binding; actual
client/context qualification remains necessary for either policy.

A route name and a derived concrete model ID must not collide within a declared
protocol scope. Reject a collision when applying configuration, not by silently
choosing one interpretation at request time. A request for a protocol the route
does not declare must fail before candidate selection; it must not be served from
another record. Each candidate must expose the declared request protocol; request
content never filters candidates. After concrete model lookup, resolve either the
request protocol's native endpoint or the declared
[conversion pair](../protocol-conversion/spec.md#supported-pairs) through the
[shared integration authority](../integrations/spec.md#endpoint-resolution).
Require the selected endpoint or pair target to exist before dispatch.

Every candidate identifies its provider and authorization; there is no later
account selector. A shared catalog entry, model-family name, or similar upstream ID must
not automatically enroll other instances. Each candidate retains its own exact
model ID, limits, prices, entitlement, and integration evidence.

Gateway model discovery exposes the same enabled concrete models and alias routes
under their declared protocols to every holder of the current shared key. Agent
registration and native configured subsets do not filter it. Report unknown or
unavailable access honestly; listing is not an inference check or automatic
enrollment.
A native model picker may show only its configured entry's selected subset.
A concrete model reports its own effective metadata. Native alias capability
projection follows the shared
[alias reasoning capability](../integrations/spec.md#alias-reasoning-capability)
rule. Response identity must remain protocol-correct; actual upstream identity
remains visible in management request metadata.

## Selection and continuity

Model selection applies only to model-bearing operations that the integration
declares selectable. A declared ID-only operation follows its reliable original
provider/endpoint/authorization binding under the
[resource-identity contract](../integrations/spec.md#supported-operations-and-resource-identity).
It must not enter candidate ranking because a model selector or binding is
missing.

```mermaid
flowchart TB
    Request["Incoming request model: public ID and request protocol"] --> Kind{"Concrete or alias?"}
    Kind -->|Concrete| Fixed["Resolve its one qualified concrete model"]
    Kind -->|Alias| Candidates["Resolve the alias's explicit concrete candidates"]
    Fixed --> Eligible["Check served protocol (native endpoint or declared conversion), non-effort capabilities, and authorization"]
    Candidates --> Eligible
    Eligible --> Model["Keep concrete fixed; select an alias candidate by effective priority"]
    Model --> Destination["Retain selected provider, model, authorization, and native endpoint or conversion target"]
    Destination --> Effort["Resolve and validate effort only here; reject without replacement before binding publication"]
    Effort --> Dispatch["Forward that model's exact upstream model ID and authorization; preserve the request protocol and convert once for the selected upstream protocol"]
```

For a new selection, capture one coherent local admission snapshot: loaded
configuration revision, accepted metadata revision, relevant provider identity
and authorization generations, every referenced input declaration/head revision
(including explicit absent or cleared heads), and one admission instant `T`.
Do not mix input heads published before and after that snapshot across rules or
candidates. A newly published head cannot mutate a captured snapshot. The
[input authority](inputs/spec.md#input-values-and-acquisition) owns publication and
whether a saved declaration's head is applicable to the loaded declaration.
Pending file settings must not supply facts under a different loaded definition.

1. Authenticate with the current shared gateway key and resolve the requested
   published public ID and protocol. No Agent, native provider entry, selected
   subset, or target default is an inference admission requirement.
2. Resolve the single concrete model or expand the alias's candidate
   source. Exclude disabled providers or models, unavailable native endpoints or
   conversion targets, ineligible conversion pairs, operation/transport or
   non-effort capability mismatches, and unavailable authorizations. Effort
   cannot exclude or rerank a candidate. Concrete access cannot expand to another
   model.
3. For a model alias, calculate each remaining model's effective priority
   under [Rule evaluation and explanation](#rule-evaluation-and-explanation) using
   that same snapshot and instant. Select the highest score; break ties by stable
   local model ID in ascending order. Do not use randomness, credential count,
   or catalog order. Equal-priority candidates use primary/standby behavior, not
   round-robin or load balancing. An unavailable primary permits another eligible
   candidate only for a new selection, never silent movement of an existing
   session. Concrete access keeps its specified model regardless of any
   model's priority-rule result.
4. Resolve effort (fixed value, then explicit map, then identity) on the
   selected destination before publishing a new binding or dispatching. An
   undeclared or unknown value is forwarded unchanged; it neither rejects nor
   replaces the destination. Resolve the native endpoint or declared conversion
   target for the same destination. Use the selected model's provider
   authorization.
   If non-effort eligibility changes before dispatch, revalidate the fixed
   model or select again among the alias's eligible candidates only while the
   selection is unbound. Any repeated selection captures a new coherent snapshot
   and instant; it must not mix old and new revisions or silently replace the
   evidence for the final decision. Do not release a retained session binding,
   send a request with stale authorization, or switch instances implicitly.
5. Capture the selection evidence required by the
   [diagnostics contract](../diagnostics/spec.md#minimal-request-record) before
   dispatch. Record the actual decision snapshot,
   ordered rule outcomes and applicable normalized input basis, calendar/base
   fallback, effective priority, configured candidate effort, effort resolution,
   and selection or tie-break reason within its bounded allowlist. An
   established-session request records its retained destination, current effort
   resolution, and original decision evidence separately, not a current ranking
   presented as its cause.

Selection consumes already published local evidence. It must not fetch an input,
resolve a secret, perform a recovery probe, or wait for an in-flight refresh to
complete in order to evaluate priority. An explicitly
opted-in service acquisition may publish facts independently under the input
authority; request admission neither starts it nor waits for it.

Known unavailable candidates may be skipped before dispatch only for a non-effort
eligibility reason. An effort rejection never enables this fallback. If no
candidate remains, return an actionable unavailable result; do not use an
unconfigured model or instance. Request-level attempts after dispatch require
the explicit
[request fallback policy](#request-fallback-and-failure-priority-override).

Selection also reads the retained routing state. When that state itself cannot be
read, no candidate has a resolvable provider identity or authorization. If the
missing identity is the only candidate blocker, report the distinct unavailable
result for the unreadable state with its storage reason instead of attributing the
rejection to candidate identity, and record the state's availability in the
selection evidence. A precise blocker that does not depend on the state stays
authoritative.

Local capacity shortage follows
[local request admission](../product/spec.md#local-request-admission), not
candidate failover or a wait for capacity. Connection and credential acquisition
use [transport deadlines](../product/spec.md#transport-deadlines); credential
refresh follows
[its coordination contract](../product/spec.md#credential-refresh-coordination),
not another priority rule or permission to replay inference.

Without an explicit failure policy, transient errors do not change candidate
eligibility, priority, or enablement. A configured failure priority override
changes preference only; it does not establish exhausted quota or revoke access.
Provider-specific evidence of unavailable authorization, non-effort capability
mismatch, or current quota exhaustion still applies within its qualified scope.
A status code alone does not establish those facts. An upstream retry hint does
not schedule replay. Ambiguous outcomes may be attempted through another provider
only under the explicit transport-error fallback option and its disclosed risk.

Quota-based exclusion requires source-qualified evidence scoped to the selected
upstream identity, authorization, and model coverage. Confirmed blocking access
follows [automatic quota suspension](#automatic-quota-suspension). A consumed
percentage alone is not evidence of blocked access.
Unknown, stale, estimated, or manually entered quota must not establish automatic
exhaustion, and a failed usage refresh must not disable access. A generic
rate-limit, capacity, transport, or network error is not proof of depleted
subscription quota. These checks change candidate eligibility, never effective
priority or membership, and do not authorize hidden replay. Exhausted included
allowance alone is not proof that upstream requests are blocked: the provider may
permit paid continuation.
An explicit provider `quota_guard` is a separate included-allowance policy.
With the guard enabled, an applicable quota observation whose
access state is `rate-limited` or `exhausted` creates an availability hold until
the earlier of the observation's applicability bound, the guard's maximum
observation age, and its announced reset. The guard is absent by default and is a
user choice about included allowance, not proof of upstream denial. Its scope is
the observation's declared coverage; it never expands to another provider or
window. Without an announced reset, no automatic quota hold is created. A hold
changes candidate eligibility only: it does not change effective priority or
enablement and does not silently move a retained session. Do not query or model
Extra Usage settings, subscription add-on wallets, or budget/spending-cap controls
for routing. A qualified API-balance observation remains valid availability
evidence. The [availability boundaries](design.md) own the evidence and hold model.

A display-only [usage source reading](../usage-analytics/sources/spec.md#readings)
is not a quota observation. It never creates a hold, suspension, recovery check,
eligibility change, or priority-rule input.

### Automatic quota suspension

Source-qualified blocking quota evidence suspends the affected provider's
authorization by default. Each provider integration owns its recognized denial
and recovery evidence. Unsupported integrations and generic HTTP statuses do
not acquire quota semantics.

| Current state and event | Required transition |
| --- | --- |
| Available; qualified quota denial or new blocking quota observation | Persist `quota_suspended`; exclude the affected provider from subsequent selection |
| Suspended; daemon restart or unrelated configuration change | Keep the suspension for the same authorization and destination |
| Suspended; fresh successful quota check confirms all covered windows available | Clear the suspension automatically |
| Suspended; failed, unknown, or malformed quota check | Keep the suspension; report the failed check separately |
| Suspended; announced reset passes | Recheck quota; passing time alone does not recover access |
| Suspended; explicit `provider quota-resume` | Clear the suspension and supersede evidence captured before the resume |
| Manually resumed; new qualified denial or new blocking quota observation | Suspend again |
| Any state; authorization or destination changes | Prior suspension does not apply to the replacement binding |
| Suspension state unreadable | Exclude affected Go routing with `quota_state_unavailable`; do not infer recovery or overwrite the state |

Stored observation records are evidence, not a schema contract. Reading never
re-runs the current parser over stored fact data: a fact written by another
build keeps the shape it was written with and never fails the file. A record is
evidence about a live binding only when this build reproduces its identity
exactly — the same binding fields and the key that owns it. Any other record
matches no live binding; an unattributable suspension record leaves its stored
key unavailable instead of suspending or resuming a live authorization. Only a
state file that cannot be read at all fails closed under the row above.

The running daemon checks suspended, enabled providers through their qualified
non-inference quota API at most once per provider per 60 seconds. This recovery
check does not start a daemon, sign in, or send inference probes. A stopped
daemon or unavailable quota source cannot establish recovery. Manual quota
refresh uses the same recovery rules.
The reserved automatic-check deadline survives recovery and manual resume, so
another denial cannot create repeated checks inside the same interval.

Suspension changes neither `enabled` nor priority. A manually disabled provider
stays disabled after automatic recovery or manual resume. Retained destinations
report `quota_suspended` without moving the conversation. Stateless aliases may
select another eligible candidate; replay of the failure-triggering request
still requires its explicit fallback policy.

Admission evidence identifies the suspension reason, source, observation time,
and known window/reset/check boundary without raw upstream bodies. Manual resume
and newer denial evidence fence older in-flight publications; an old successful
check cannot clear a newer denial. Inspection never acquires or changes state.

If saving a confirmed denial fails, preserve the upstream rejection and retain
the affected binding's suspension in the running daemon. Report pending
persistence and unconfirmed durability; protection across process loss is not
guaranteed until the save succeeds. Later admissions must not treat an older,
still-readable disk record as recovery. Retry local persistence before any
automatic recovery check. A fresh manual resume supersedes the pending denial;
an independent stale quota check does not.

### Request fallback and failure priority override

Fallback is opt-in on each stateless model-alias definition. It uses
only that alias's explicit candidates and preserves the admitted configuration,
request protocol, and request parameters. Each attempt resolves its own native
endpoint or declared conversion for that candidate. The gateway is a plain model provider for its
callers: any authenticated request is routed and forwarded unchanged, whatever
client sends it and whether or not it carries complete independent context or
upstream-owned continuation/resource references. A recognized native client
context only grants that conversation destination affinity; it never gates
entry. Fixed concrete requests and retained sessions keep their destination
while it stays valid; upstream-owned references are forwarded as-is and may be
rejected by the upstream itself. Provider-side native requirements (the session
or client identity an upstream itself demands) still filter candidate
eligibility.

| Condition | Request behavior |
| --- | --- |
| Configured upstream HTTP error or configured connection/transport failure before delivery | Select the highest-current-priority eligible, unattempted provider among the admitted alias candidates. Resolve its own endpoint or declared conversion target, model, authorization, and explicit effort from the original request. Upstream failure classes are evaluated before client-protocol error rendering. |
| A provider reports a qualified quota denial and the alias selected `quota_denials` | Record the denial before delivery, then select the highest-current-priority eligible, unattempted candidate. The denial remains suspension evidence for later requests. |
| A provider has already been attempted | Never attempt that provider again within this request, including through another of its models. No delay, waiting queue, or same-provider retry loop. |
| Later candidate fails request/effort validation | Reject; fallback cannot evade validation or silently change controls. |
| No unattempted eligible candidate remains | Deliver the last upstream HTTP rejection when available, or the transport failure. Retain the attempted-provider chain. |
| Successful response delivery has begun, including streaming headers | Never switch, splice output, or replay after partial delivery. |
| Client cancellation, local capacity failure, or local validation failure | Do not fallback or count it as a provider failure. |

HTTP error classes, connection/transport conditions, and provider-qualified quota
denials are explicit user choices, not inferred quota signals. Selecting 5xx or
ambiguous transport failures must disclose possible duplicate execution and
billing. A qualified quota denial is recognized from provider-structured evidence,
not from a bare HTTP status. No response bytes is not proof of no upstream
execution. There is no implicit inference timeout or background recovery probe. A
request retains one local active slot across all attempts.

A provider may opt into one failure priority policy. Its condition list is
independent of an alias's fallback conditions. Matching failures from gateway
attempts across its models count toward the configured consecutive threshold;
fallback success on another provider cannot clear that count. A complete,
observed successful attempt clears an ordinary streak. Unmatched errors,
cancellation, or unknown completion neither increment nor clear it.

| State or event | Priority and state effect |
| --- | --- |
| Threshold reached | Fix the provider's models to the configured replacement priority until trigger time plus configured duration. This overrides signal, calendar, and base scores, not enablement. |
| Override active | Further errors do not extend expiry; success does not shorten it. Other providers' states are independent. |
| Exact expiry | Old streak is zero; evaluate ordinary priority rules again. No recovery request is sent. |
| Explicit failure reset | Clear the provider's streak and override without changing desired configuration, observations, history, or bindings. Outcomes from requests admitted before the reset cannot recreate that state. |
| Restart or diagnostic history clear | Preserve the original override expiry and streak. |
| Authorization or semantic policy replacement | Old state and late old-admission outcomes cannot affect the new authorization/policy, including replacement followed by restoration of the original policy. Same-policy reloads and provider ID renames preserve state; pending saved edits do not reset a still-loaded policy. |

Concurrent outcomes are applied atomically in observation order. Priority state
is independently retained operational state, not a mutation of configured base
priority or a derivation reconstructed from diagnostic history. Read/explain
shows normal score, current fixed override, streak, trigger reason, and absolute
expiry; clearing history must not clear the override. A later fallback attempt
reads current failure priority state without interrupting an already dispatched
attempt. No existing session is reassigned by a priority change.
Admission-time lineage, input heads, metadata, and endpoint resolution remain
available to fallback even when an unrelated configuration reload occurs while
an earlier attempt is running. A later attempt uses current failure overrides,
not a reconstruction of its admitted identities from the replacement configuration.


Continuity belongs to the shared alias definition and applies to every declared
protocol: session-stable by default, stateless only by explicit configuration and
qualified request context. The
[configuration contract](../configuration/spec.md#model-aliases) owns its field.
Concrete mappings always keep their fixed model; they do not rank alias
candidates.

Session-stable alias selection requires a reliably established conversation
identity using supported native conversation identifiers and their origin scope,
selected public ID, and request protocol. The shared gateway key authenticates access,
not a caller or conversation; the key or model alone must never merge unrelated
conversations. An Agent target/native provider may contribute scope only when
independently established, not inferred from that key. This is request-correctness
and continuation safety, not a permissions boundary between the user's tools.
The binding retains the same provider instance, upstream model, authorization
identity, and either the native protocol endpoint or the declared conversion pair
and target. The request protocol remains part of the binding key; the upstream
protocol is destination evidence and cannot silently change between turns.
Concurrent first requests for the same session must converge on one selection.
Calendar and input-validity boundaries, candidate additions, new instances,
priority/schedule/rule edits, rule reordering or disabling, and input replacement,
clearing, or expiry affect new sessions only. They must not rerank, move, or by
themselves block an existing binding. A separate qualified authorization or
compatibility change can still block continuation under the rules below.
A verified new session allows a new selection; changing the clock or refreshing
an input does not establish one.
Changing a model effort map or a candidate's fixed effort preserves the
destination binding; subsequent admissions resolve using the current snapshot
under [Request parameters](#request-parameters). In-flight requests keep their
admission-time effort and configuration snapshot.


Activation must block affected bound sessions, without reassignment, when their
retained candidate leaves the alias's explicit list, the alias is disabled, or
that definition's effective continuity changes. A disabled destination, removed
upstream authorization, incompatible integration/protocol/base change, removed or
retargeted conversion pair, or another incompatible provider/alias edit likewise
blocks continuation rather than silently moving the session. Changes to another
candidate do not block an otherwise compatible retained destination.
The operation and its optional dry run distinguish these blockers from
new-session changes and identify affected alias definitions and bound sessions.
Removing and later restoring membership, re-enabling the alias, or
restoring continuity must not revive a session blocked by that activation.
Its retained destination, blocking reason, and original selection evidence remain
available; no subsequent ranking may rewrite them. Native name/selection/default/
role changes or target/native-entry removal do not change shared publication,
revoke the gateway key, or invalidate independent gateway bindings. A separate
upstream login-source scope or authorization change still has its normal blockers.
Shared-key replacement changes access for subsequent requests, never a session's
namespace, retained destination, original evidence, or blocked state.

In-flight attempts retain their admission-time configuration, metadata, selected
provider/model, resolved endpoint, and authorization snapshots through activation
and input publication. Policy activation does not reassign an attempt. An explicit
stateless fallback may start another attempt under its admitted candidate policy;
current failure overrides affect that later selection. Upstream conversation,
response, file, and cache IDs must not cross account or provider boundaries.

OpenCode Chat Completions may establish its first gateway binding from its
native `x-opencode-session` affinity and complete independent conversation
history, including a conversation started before tmax. No creation-time check or
manual new-chat step is required. This also permits re-establishing a missing
binding from full context; the newly selected provider can differ from a lost
binding. Upstream-owned response, file, and conversation references are excluded.
Existing retained or blocked bindings always take precedence; a priority change,
resume, or restart never silently reassigns them. Other adapter paths retain the
new-session requirements below.

Retain session bindings across normal gateway stop/start and process restart.
Clearing or evicting request history must not clear those bindings or their blocked
status. Except for the full-context OpenCode path above, if a binding is lost
through runtime-state loss or expiry, do not treat
the next request as unbound. The adapter's qualified session mechanism must
distinguish a trusted new session, carrying no prior upstream-owned continuation
state, from an existing session before a fresh selection is allowed. If it cannot,
the affected scope remains blocked until an adapter-qualified native reset or
new identity scope establishes that separation. A user action labeled "new chat"
is not sufficient evidence by itself. Do not invent identity headers or a session
catalog, add a reset command, or use a session TTL to silently turn continuation
into a new selection. Sessions blocked by incompatible activation require the same qualified
new-session or native-reset boundary; restoration of configuration alone is not
recovery.

An alias definition may explicitly select `stateless`, but forwarding under it
requires a qualified client supplying complete independent request context
without upstream-owned continuation state. The operation and its optional dry
run disclose that model and provider authorization may differ between calls,
including within a human conversation. Without safe conversation identity,
session-stable alias forwarding is unavailable; only explicitly supported
stateless or fixed-concrete paths may remain usable. An unknown client is not
qualified merely because `stateless` was requested. The gateway must not infer
session identity from prompt text or reconstruct conversation history.

OMP 18.12.6 Chat Completions requests with complete message history and no
session headers may use an explicitly stateless alias. This qualification
must not establish a session binding or accept upstream-owned continuation
state. Other OMP versions and protocols remain unqualified for this path.

DSH 0.2.1-rc.2 requests with its qualified native User-Agent, complete independent
input, and no session headers may use explicitly stateless aliases on Chat
Completions, Responses, or Messages. Responses additionally requires `store:
false` and no upstream-owned continuation. This establishes no reusable session
identity; session-required aliases and provider client/session restrictions
remain separate requirements. Other DSH versions remain unqualified.

## Agent model configuration and user experience

Priority metadata must remain visible when configuring native upstream entries.
A user can select a concrete model without creating a model alias or running
the gateway. A no-inference alias preview may suggest one concrete model under
current rules, but is not dynamic native routing, a mutation, or a reservation.
An explicit operation selects that provider entry and model.
The adapter maps them into native provider/model fields and credential scope;
it must not assume native support for tmax's qualified-name syntax or send a
model-alias ID upstream without resolving a concrete model. Time boundaries, input facts, and priority evaluation never
rewrite native files or alter that concrete selection. Dynamic alias
selection requires requests to pass through the independent model gateway.

Native model selections and any required gateway readiness must exist before
their effective use. Supported adapters provide discovery metadata or write the
native static model list as needed, preserving all declared providers or blocking
unsupported multi-provider configuration. Runtime native selection must not
create providers or model aliases, mutate management settings, or require a
cross-agent callback. Static lists need explicit reapplication when changed.

An agent with a local provider key tmax may display tmax/L0 or
tmax/deepseek-v4.1-flash for alias IDs L0 and deepseek-v4.1-flash. The request
model value is the alias ID without that Agent-local prefix. The key tmax is
not a new upstream provider and need not have the same spelling in every agent.
Agent adapters must distinguish their display syntax from the transmitted model ID.

The Models view must distinguish concrete models from model aliases.
Summaries show their identities, declared protocols, explicit candidates, and
availability. Explicit detail and explanation reads expose metadata provenance,
effective capabilities, base/effective priority, calendar fallback, and the
[rule explanation](#rule-evaluation-and-explanation). Concrete inspection covers
all supported served protocols unless explicitly filtered; inference and agent
selection still require an explicit protocol. It reports each agent's capability
projection under `native_projection`, keyed by `pi`, `omp`, `opencode`, `codex`,
`hermes`, and `dsh`. The `opencode` entry adds a `protocols` map keyed by the model's
actual published protocols, each with the same projection shape, while its top
level uses the first published protocol. The
[agent result contract](../cli/agents/spec.md#agent-result-data)
owns the projection shape and states. Alias inspection must resolve one configured
route by its ID; `--protocol` is an optional projection filter that the route must
declare. Concrete inspection exposes its configured protocol-scoped `effort_map`
alongside the existing definition and effective upstream declarations. Its separate
`gateway_projection`, keyed by protocol, uses caller-facing inputs after maps;
`native_projection` retains actual upstream capabilities for direct entries.
Alias inspection exposes its configured candidate-effort map.
Alias inspection also exposes the [common input capability](../integrations/spec.md#common-input-modalities),
its candidate declarations and accepted metadata provenance, and per-Agent native
representations. These derived declarations do not change candidate
eligibility, priority, session bindings, or the backend-stable effort rule.

Explanations expose `candidate_reasoning_effort` for each evaluated candidate and
the selected destination; null means no fixed override, not a selected upstream
default. A no-request explanation does not invent caller input or map resolution.
Retained-session explanation distinguishes current configured effort from the
original decision.
Detailed Agent views distinguish each native provider's source, selected subset,
scope, and applied/effective state. Gateway views expose the shared published
list, alias-definition continuity, listener/key readiness, and blocked-session
reasons, not target permissions. Calendar/gate previews show the
saved zone and UTC offset, separately from input validity/horizon boundaries.
An acquisition timer does not promise a future fact or priority change.

CLI and Web must provide a no-inference selection preview for an explicit model
ID, request protocol, supplied instant, and any known client requirements. The
[CLI explanation contract](../cli/models/spec.md#model-explanation) owns operands
and result fields.

| Context | Model identity and scope |
| --- | --- |
| No Agent | Public qualified concrete or alias ID; assess gateway requirements. |
| Declared target without a native entry | Public ID; assess the target's native compatibility without requiring saved selections. |
| Declared native entry | Upstream-local model ID for a direct entry; public route name for a relayed entry. The model need not already be selected there. |
| Undeclared Agent/path | Public ID and explicitly inspected native scope; do not register or import the target. |

This is configuration/compatibility advice, not permission. Capture
configuration, metadata, input heads, and context coherently for the selected
file or loaded state; disclose their revisions and the observation/read instant.
Use the read instant as `T` unless `--at` supplies one explicitly. Every candidate
and rule in that preview uses the same `T`.

`--at` evaluates only held facts that are applicable at that supplied instant.
It must not retrieve old input heads, infer past declarations or identities,
use an observation with `observed_at > T`, replay refreshes, or predict a future
refresh. A future instant within a held fact's validity permits only a
conditional evaluation of that fact, not a forecast of future quota consumption
or continued availability. A past-instant preview is not evidence of what was
known or selected in an earlier admission. Missing historical basis must remain
unknown, not be reconstructed from current inputs.

For an alias selection, show the shared definition's effective continuity and
any supplied native context separately. No Agent is required to explain it.
Show the selected model and provider, excluded candidates with reasons, ties,
each eligible model's rule outcomes and fallback, and unknown availability.
A concrete preview may explain its effective priority, but must identify that
the fixed destination is not chosen by ranking. An existing-session preview
shows its retained destination, original decision evidence when available, and
any blocking reason, not the winner for a new session. A configuration operation
and its optional dry run must separately disclose effects on new sessions,
bound sessions blocked at activation, and in-flight requests retaining their
snapshots. Previews and dry runs must not reserve authorization, resolve secrets,
refresh a login, acquire inputs, start acquisition, or consume quota. Candidate
eligibility may change before a live request; unknown remote status must not be
labeled verified.

## Pricing boundaries

An alias name does not claim a globally minimal bill or a benchmark ranking.
Input, output, cache-hit, cache-storage, currency, context-length, and subscription
charging rules can make cost incomparable. Priority schedules encode the user's
choice without needing predicted token use.

A priority rule applies to a provider instance's model. A DeepSeek API
promotion must not be copied to a reseller, another account's negotiated plan, or
a subscription product with a different billing contract. Catalog prices do not
establish peak/off-peak periods or automatically create schedules. Source evidence
is owned by [Integration support](../integrations/spec.md#time-dependent-pricing).

## Worked priority example

This is a user-defined illustration, not a provider price comparison or an
integration support claim. The configured instance IDs are deepseek and bigmodel;
their registered upstream model IDs are deepseek-flash and glm-5.3-flash. Both
instances are assumed authorized and qualified for the requested protocol. The
alias `L0` explicitly lists both models; the example schedule zone is
Asia/Shanghai. `L0` is an arbitrary public name, not a built-in role.

| Qualified model name | Base priority | Daily override |
| --- | --- | --- |
| deepseek/deepseek-flash | 60 | 00:00 inclusive to 08:00 exclusive: 100 |
| bigmodel/glm-5.3-flash | 80 | None |

A new session at 07:59 selects deepseek/deepseek-flash; at 08:00 a new session
selects bigmodel/glm-5.3-flash. The client-facing ID remains L0. Upstream requests
use deepseek-flash and glm-5.3-flash respectively, without the tmax provider prefix.
The first session retains its original selection. Adding a second DeepSeek account
creates deepseek-2 with a distinct deepseek-2/deepseek-flash model. That model
can have its own priority and schedule; it enters `L0` only through an explicit candidate edit.

Both DeepSeek instances can reference the models.dev deepseek entry. The current
directory's deepseek-flash upstream ID and its DeepSeek V4.1 Flash display/canonical
metadata are different fields. A name such as deepseek-2/deepseek-v4.1-flash is valid
only if that exact suffix is registered for the configured upstream; local instance
renaming never translates one upstream model ID into another.

## Signal and calendar scenarios

These illustrations use explicit user choices, not defaults or provider tariff
claims. Each model must already be registered, authorized, support the route's
declared protocols, and be included in the model alias. They do not qualify an
otherwise unsupported
subscription integration or assert an upstream model ID.

### Announced Codex reset

A user declares a reset input for the relevant Codex subscription provider and
its explicitly covered models. The user may select a supported
`codex-resets` source or a distinct manual channel under the
[input contract](inputs/spec.md#input-values-and-acquisition).
For one model, rule `announcement` references that reset input with
`reset_within_seconds = 86400` and replacement priority `120`. Assume the
model's calendar/base fallback is `60` and another eligible candidate's score
is `100`.

An applicable scheduled reset within the next 86400 seconds makes
`announcement` match and the model win a new selection. Exactly 86400 seconds
before reset is included; an earlier instant is outside the horizon. Expiry,
withdrawal, or the announced instant removes this basis for new selections.
Neither a match nor the passing of that instant verifies an actual reset,
account quota recovery, or candidate eligibility. The existing session retains
its destination, and concrete native configuration remains unchanged.

### Weekly allowance close to reset

A user declares a quota input scoped to the GLM subscription's weekly allowance
and exact covered models. Use a qualified provider source only when supported;
otherwise an explicit manual channel remains visibly manual. For a model,
rule `weekly-allowance` references that quota input with
`remaining_at_least_percent = "60"`, `reset_within_seconds = 86400`, and
replacement priority `110`. Assume another eligible candidate scores `100`.

A fresh applicable value of `"60"` or more, with a future weekly reset at most
86400 seconds away, makes this rule match. A smaller exact decimal percentage
or a reset outside the horizon makes it false. With no applicable retained head,
an unavailable normalized percentage, missing value, old window, expired value,
or changed provider identity makes the rule unknown, not zero. A failed refresh
does not discard a still-applicable prior head. The calendar/base fallback remains
available when no signal matches. Without a time gate, a matching signal rule
supersedes even a lower daytime calendar score.

To preserve a user-declared expensive daytime period, the user may give
`weekly-allowance` a `time_window` for every weekday, `start = "20:00"` and
`end = "08:00"` in the model's saved zone. This overnight gate permits the
boost at 20:00 and blocks it at 08:00, using the same calendar semantics as the
daytime schedule below. During the expensive period the rule is false with
`outside_time_window` and does not consult its quota head; the calendar fallback
applies unless another signal rule matches. At night, both the gate and quota
predicates must hold. This rule does not consume allowance, manufacture work,
prove exhaustion or recovery, or move a retained session.

### User-declared expensive period

A user assigns a GLM or DeepSeek model base priority `80` and weekly calendar
priority `20` for 08:00 inclusive to 20:00 exclusive in its saved IANA zone.
With no matching signal rule, new selections use `20` within the interval and
the date-specific/weekly/base fallback applicable at its exact end. Date
exceptions, overnight rules, effective date limits, and daylight-saving behavior
remain governed by [Time rules](#time-rules). These priorities express the user's
preference, not a measured live tariff. An ungated matching signal rule still
wins over the calendar period. The preceding gated quota example preserves the
daytime fallback instead. The preview must disclose the gate result and actual
precedence. Existing sessions and explicitly fixed destinations remain fixed.

## Multi-source model alias example

An agent displays tmax/deepseek-v4.1-flash when its local gateway provider key is
tmax and the configured model-alias ID is deepseek-v4.1-flash. The route declares
`chat-completions`, and its explicit candidates can be:

| Concrete candidate | Metadata source | Exact upstream request model |
| --- | --- | --- |
| opencode-go/deepseek-v4.1-flash | opencode-go | deepseek-v4.1-flash |
| opencode-go-2/deepseek-v4.1-flash | opencode-go | deepseek-v4.1-flash |
| deepseek/deepseek-flash | deepseek | deepseek-flash |

The two Go instances use separate authorizations despite sharing catalog metadata.
The official DeepSeek instance uses a different upstream model ID. Explicit
membership, not name matching or canonical metadata, connects these models to
the model alias. The example uses registered source IDs, not a claim that all
three integrations or their model versions are equivalent or currently verified.

For a new session, the configured model priorities, calendar schedules, and
ordered signal rules select among eligible candidates. The agent keeps requesting
the same alias ID; the gateway
forwards the selected candidate's exact upstream ID and credentials. Adding another
Go instance does not enroll it automatically. Candidate additions and ranking
changes leave in-flight and established-session destinations stable. Removing a
retained candidate blocks that session on activation without reassignment.
Only an explicitly configured stateless fallback permits another attempt before
response delivery; retained-session errors do not replay on a sibling.

## Acceptance boundary

1. Publish arbitrary model-alias IDs such as `L0` and `coding` with declared
   protocols and explicit candidates, preserve those IDs across scheduled
   selection changes, and forward each candidate's exact upstream model ID. No
   alias name supplies a preset.
2. With no matching signal rule, prefer a lower-base-priority model during
   its configured calendar override and return to the fallback order at the exact
   exclusive end. Exercise multiple daily windows, weekdays, weekends, date
   exceptions, overnight intervals, effective date limits, saved time zones, and
   both daylight-saving transitions.
3. Reject overlapping same-precedence rules and invalid zones. Equal priorities
   must select the same model regardless of catalog iteration order or local-ID rename.
4. Keep candidate membership stable when priorities change. Reject a missing or
   empty declared protocol list, a missing, empty, duplicate, or unregistered
   alias candidate list, and a candidate that does not publish every declared
   protocol, all as invalid configuration.
   A valid alias with no eligible candidate must fail rather than select an
   unconfigured model or another wire protocol.
5. Exercise fixed concrete access and one- or multi-candidate model aliases.
   New instances must not enter an existing alias automatically; explicitly added
   instances may rank independently without retargeting sessions or merging identities.
6. Keep streaming, subsequent tool turns, and concurrent first turns on one
   conversation destination across a time boundary. Separate unrelated tools'
   conversations through qualified identifiers/scope, never the shared key or
   public model alone. A verified new session uses the new ranking; a lost
   binding or disabled destination must not silently reroute.
7. A selection preview must explain the same rules used for live routing without
   an inference call, input acquisition, authorization reservation, secret
   resolution, or login refresh. Show the common instant and configuration,
   metadata, and input revisions, ordered outcomes, calendar fallback, shared
   alias continuity, and retained-session blockers. Explain public gateway models
   without an Agent; optional native context is advice, not a model permission.
   Operations and their optional dry runs distinguish new-session effects,
   activation blockers, and in-flight requests retaining their snapshots.
8. Configure one target with both direct and relayed native entries. Direct
   entries select exact provider-local IDs, relayed entries reference provider
   `tmax` and select public route names, and defaults/roles identify the native
   entry. Preserve provider-specific endpoint and credential handling without
   dropping unsupported entries or adding a duplicate route. Time cannot rewrite
   concrete native selections, and direct entries do not require a running tmax
   gateway.
9. Resolve duplicate upstream model IDs under different providers independently.
   Preserve a model ID containing `/` by splitting its qualified name only once.
   Reject unknown qualified references without fuzzy lookup or passthrough.
10. Keep one model across supported protocols within one instance, but distinct
    models for two instances using the same catalog entry. Apply protocol-specific
    capabilities without duplicating settings. Label edits and ID renames must
    preserve model identity, dependent references, and live destinations.
11. Load models.dev metadata for two differently named instances. Use upstream
    model IDs rather than display or canonical IDs. Keep custom models possible
    without a directory entry, and missing metadata unknown rather than free or supported.
12. Refresh the catalog while preserving local IDs, credentials, endpoints,
    overrides, model enablement, explicit alias candidates, schedules, input declarations, and ordered
    priority rules. A failed refresh or missing entry must be visible without
    deleting configured access or retargeting inference.
13. Use the same model priorities, alias definition, and definition-owned
    continuity across compatible native and unmanaged clients, without agent/project
    priority overrides or per-client permissions. Equal priorities retain stable
    primary/standby selection rather than alternate by request or account count.
14. Exclude confirmed depleted models only within the evidence's identity,
    model, and current-window scope. Stale, estimated, manual, missing, or failed
    observations must not create quota exclusions. A new eligible candidate must
    not inherit another session's state or trigger replay of an executed request.
15. Resolve provider and model metadata from one selected catalog entry plus local
    overrides. Preserve inherited object siblings, replace arrays, retain valid
    explicit false/zero/empty values, and restore inheritance only when an override
    is removed. An override must affect only its owning instance.
16. Separate metadata, local IDs, credentials, endpoints, and routing settings.
    Shared catalog entries and environment-variable suggestions must not merge
    authorizations. Catalog `api` remains endpoint guidance, not a protocol-base
    override. Explicit endpoint changes and accepted capability changes report
    their provider, route, retained-session, and agent impacts, including optional
    dry-run impact; discovery must not become a higher-precedence metadata source.
17. Derive shared gateway publication from enabled concrete/alias definitions and
    declared protocols without a separate publishing resource. Serve compatible
    clients with the current shared key and no registered Agent, selected subset,
    or default. Agent subset edits/removal neither filter requests nor revoke
    shared access. Unknown, disabled, unavailable, or protocol-incompatible IDs
    fail without implicit registration or fallback.
18. Resolve deepseek-v4.1-flash to the three explicit models in the multi-source
    example, including DeepSeek's different upstream ID. Preserve instance-specific
    metadata and credentials; an additional matching provider must not join implicitly.
19. Reject concrete/alias public-ID collisions within a declared protocol scope.
    Distinguish the native agent's tmax prefix from the route ID, and populate
    model availability before native selection without relying on a runtime
    selection callback.
20. Preserve explicit and omitted native request parameters through concrete and
    alias forwarding except explicit model effort maps and fixed candidate effort
    under [Request parameters](#request-parameters). Verify fixed > map > identity
    precedence after selection, single-step selected-backend native encoding,
    omission preservation, metadata/protocol rejection, and retained destinations.
    With the same routing snapshot and other constraints, varying only effort
    must retain the selected backend or reject before binding publication and
    dispatch, without fallback or retry. Native alias choices are the intersection
    of candidate input sets after maps and fixed restrictions. Direct native
    entries retain actual upstream capabilities; Messages maps and fixed writes
    remain rejected. Metadata never chooses values; do not clamp, infer a map,
    synthesize switches/budgets, or move retained sessions to repair incompatibility.
21. Keep transient request failures as observations without automatically cooling
    down a model or changing its priority. A later new selection may choose
    it again; provider-qualified authorization, capability, or quota exclusions
    still apply. A failed send with uncertain upstream execution must not cause
    hidden replay, even before the first downstream byte.
22. Preserve historical selection reasons after configuration, metadata,
    schedule, rule order/definition, input-head, or local-ID changes. Current
    selection previews must not rewrite that evidence or reconstruct missing
    old facts. Request-history eviction or clearing must not release a retained
    destination or erase the binding's original decision basis.
23. Accept optional `session` or `stateless` continuity on each shared alias
    definition, defaulting to `session`. Reject continuity on native provider
    entries, their model selections, concrete mappings, defaults, or roles.
    Defaults/roles remain references to selected native entries; a default may
    additionally carry one effort under the
    [agent default contract](../cli/agents/spec.md). Require actual independent-context qualification for stateless
    use, and safe conversation identity for session-stable alias forwarding.
24. Remove a retained candidate through an explicit candidate edit. On activation,
    block only affected bound sessions without reassigning them; unaffected
    retained destinations continue. Disable an alias or change that definition's
    effective continuity and block its affected bound sessions. Preserve in-flight
    snapshots and historical selection evidence in each case. Re-add the candidate,
    re-enable the alias, or restore continuity: none may silently revive the blocked
    old bindings.
25. Add candidates, edit priorities/schedules/rules, or update/clear/expire input
    facts without changing established destinations or blocking bindings merely
    because ranking changed. Only verified new sessions use the changed
    candidate set or ranking; an existing blocked session is not a new one.
26. Preserve bindings and blocked state across normal stop/start, restart, and
    request-history clearing. A blocked scope permanently loses destination
    affinity: its requests are served by normal selection instead of being
    rejected, the block is never reassigned, cleared, or recorded over, and no
    generic new-chat action, invented identity, or configuration restoration
    repairs affinity. When binding state is lost, allow a fresh selection for
    the full-context OpenCode path above or a trusted new session distinguished
    by the qualified adapter from continuation.
27. Add a target before configuring native providers, selected models, or a default,
    then use it as a provider's native-login source. It remains valid but incomplete
    for native model application, not an invalid source or a gateway prerequisite.
    Replace a native entry's source by validating its existing IDs/protocols and
    dependent references as-is, without requiring an empty list or implicitly
    clearing/repairing selections. Reject unresolved references.
28. Add, replace, reorder, disable, re-enable, and remove named rules without
    changing retained rule IDs or model identity. Reject missing or cross-provider
    inputs, invalid quota/reset fields for the derived kind, missing exact model
    coverage, and removals that leave references unresolved, including disabled rules.
29. When multiple signal rules could match, the first enabled match replaces
    the score even when a later rule has a higher number. False, unknown, and
    disabled rules do not block a later match. Show later enabled rules as
    shadowed, never as independently evaluated winners. With no match, preserve
    date-over-weekly-over-base precedence and calendar overlap rejection.
30. Preserve exact boundary behavior at `observed_at`, `valid_until`,
    `reset_at - reset_within_seconds`, and `reset_at`, including fractional
    instants, exact decimal percentage comparisons, and exact remaining/total
    comparisons. A ratio of `"1"` to `"3"` meets `"33.33"` but not `"33.34"`
    without rounding or a fabricated percentage. Apply signal time gates at their
    saved-zone inclusive start and
    exclusive end, including date clipping, cross-midnight windows, and both
    daylight-saving transitions. Future observations cannot influence an earlier
    instant. Expiry or the announced reset time removes the old basis without
    proving quota recovery.
31. Represent and explain all three [signal and calendar scenarios](#signal-and-calendar-scenarios):
    announced Codex reset, substantial weekly GLM allowance close to reset, and
    a user-declared expensive GLM/DeepSeek period. Show manual versus fetched
    provenance, user-chosen horizons/thresholds, optional time-window gating,
    signal-over-calendar precedence, unchanged candidate filters, and
    verified-new-session behavior.
32. Capture one configuration/metadata/input snapshot and instant for all
    candidates while another operation publishes a head. A new publication
    cannot change an in-flight snapshot. Pending saved input definitions or
    changed authorization generations cannot lend incompatible facts to loaded
    definitions. Admission never resolves secrets or waits for an
    in-flight acquisition.
33. Evaluate `--at` only against applicable held facts and the explicitly
    selected configuration state. Missing past heads remain unknown; a future
    preview must not predict acquisition, future quota consumption, or completed
    reset. History and retained-session previews use captured decisions rather
    than rerunning current ranking.
34. Missing, cleared, expired, invalidated, or otherwise unavailable input heads
    deactivate only dependent rules. A failed/unsupported acquisition alone
    leaves an existing applicable head usable only through its original expiry.
    Keep unavailable reasons distinct from false predicates and independently
    qualified exhaustion evidence. Neither manual input nor reset announcements
    may expand membership, bypass authorization/capability filters, or cause
    request replay.
35. Use one known integration fixed protocol map for native upstream entries and
    gateway dispatch. Resolve custom protocols only from explicit bases in the same
    provider; an omitted custom protocol is unavailable. Neither catalog `api`
    nor a request can guess a base or repair `/v1`. Reject undeclared operations
    and ID-only calls without a reliable original binding instead of selecting
    a current winner, searching resources, rewriting IDs, or failing over.
36. Apply `quota_guard` only to an applicable quota observation whose declared
    coverage includes the candidate and whose access state is `rate-limited` or
    `exhausted`. A hold ends at the earlier of the source applicability bound,
    the guard's maximum observation age, and the announced reset; no announced
    reset creates no automatic quota hold. A generic rate-limit, capacity,
    transport, or unknown failure is not quota evidence. The hold changes
    candidate eligibility, never effective priority or enablement, and does not
    reassign a retained destination. When every candidate is held, report the earliest
    recovery boundary without dispatch or a guessed reset.
