# tmax product specification

Shared terms are defined in [CONTEXT.md](../../CONTEXT.md). This document defines
the target product, not the behavior already available in the executable.

## Vision

tmax lets individual developers control and reuse their model access across
coding agents, and use their existing services and subscriptions more fully
through user-defined dynamic priorities.

The primary users have multiple coding agents and multiple model services or
subscriptions. They must be able to reuse supported access without reconstructing
its setup for each tool. Reuse remains subject to actual agent capabilities and
provider restrictions; a subscription is not universal API access.

Users decide the rules, either directly or through their own calling agents.
tmax must expose rule-management capabilities through its CLI and document their
meaning so any calling agent can understand and use them. tmax executes configured
rules automatically as their inputs change and must explain the resulting
priorities and their basis. It does not infer the user's preferences or author a
consumption strategy.

Rules must support priorities driven by remaining quota, reset announcements,
and time-dependent prices. Representative user intentions include:

- Prefer models using a Codex subscription when an applicable reset is announced.
- Prefer models using a GLM subscription when much of its weekly allowance
  remains and the window is close to resetting.
- Lower GLM or DeepSeek model priority during a period the user identifies as
  more expensive.

These are possible user rules, not default policies, current tariff claims, or
permission to expand the configured candidate set or move an established session.
The user decides how to use the resulting access. tmax must not manufacture work
to consume an allowance, decide which tasks are worth doing, or promise optimal
spending or complete quota consumption.

tmax must read supported information sources and accept information explicitly
registered by the user or their calling agent, with its source distinguished.
Codex reset announcements can come from services such as
[Codex Resets](https://codex-resets.com/) or explicit registration. An announcement
is not proof that a reset happened or that an individual account's quota recovered;
passing the announced time does not establish either fact.

If a required input is missing, stale, or otherwise unreliable, the dependent
rule must not affect priority. Other evaluable rules and the base priority remain
available, and the reason must be visible. Unknown data is not zero quota and
does not by itself disable a provider.

The product promise is complete rule-management capabilities, accurate execution,
and explainable results, not an autonomous assistant or an inferred optimizer.

## Purpose and scope

tmax lets one person manage model access through locally named provider instances,
including multiple accounts for one service, authentication, billing information,
and access for local coding agents. It is CLI-first, with a supplementary local
Web interface. Users can manage native model-provider settings, run a local
model gateway, or combine both, with each operation reporting its actual effect.
Any calling agent able to run local commands may use tmax; it does not need a
tmax-specific runtime integration. The calling agent interprets the user's goal
and chooses operations. tmax supplies explicit capabilities, checks its domain
invariants, executes requested changes, and reports evidence. It must not embed
an assistant, infer an operation sequence, or require a wizard or approval system.

Native configuration management must support Codex, stock pi, omp, OpenCode,
Hermes Agent, and DeepSeek Harness (DSH) as distinct Agents. This list does not restrict which
assistant may call tmax. The initial provider scope includes
[Codex subscription access](../integrations/codex-subscription/spec.md),
[OpenCode Go](../integrations/opencode-go/spec.md),
[Kimi Coding Plan](../integrations/kimi-coding-plan/spec.md), and the
[official DeepSeek API](../integrations/deepseek/spec.md).

Agent session portability is a separate local capability: tmax must be able to
list native Agent sessions and create a new native session in another declared
Agent target from a selected source session. The source is read-only; the
destination session is native-owned; no provider configuration, credential, model
default, role, or routing state is imported. Each imported session is bound to an
existing primary working directory: the source session's recorded working
directory by default, or an explicit absolute `--cwd`. A missing or unrecorded
source directory fails unless `--cwd` supplies an existing directory; tmax never
falls back to the target. The destination directory selects the destination
Agent's own project context, and tmax copies no project files, instructions, or
settings. Additional native workspace roots are not imported. The capability
does not extract, store, or manage credentials; it does not guarantee redaction
of secrets already present in recorded message text or tool output. This is not
synchronization, backup, or a central conversation store. The
[session contract](../sessions/spec.md) owns its behavior.

The user must be able to answer four questions: which access do I have, which
agent uses it, what will a change affect, and what quota or renewal information
is actually known?

Model management must support concrete models mapped directly to agent settings,
rule-driven dynamic priorities, and model aliases backed by explicit concrete
candidates. Alias IDs such as L0, L1, coding, or deepseek-v4.1-flash are arbitrary
user-defined names with no built-in meaning. [Model selection](../model-routing/spec.md)
owns candidate validation, selection, and time-based schedules.

Provider and AgentTarget are the principal independently managed objects. A Model
is a provider-owned child, referenced by `provider-id/model-id`, not an independent
service or cross-provider catalog entity. A ModelAlias is one named route declaring
its protocols and referencing existing models; each alias candidate is a model
reference plus alias-local settings, with no independent identity or lifecycle.
Account identity
is optional observed information, subscription information is optional provider
data, and authentication is provider configuration with separately protected
credentials. Session bindings and observations are runtime state. The
[design boundaries](design.md#product-structure) state their ownership.

Provider entries have two delivery forms: direct and relayed. The difference is
whether tmax is on the inference request path. Direct delivery keeps tmax off
that path. Relayed delivery sends every request through the gateway. Both forms
exist independently. A target may contain direct and relayed entries together
where its native capabilities permit; there is no target-wide mode.
The gateway forwards each request under the protocol the caller used. It may
serve a different native protocol only through an explicit provider
[protocol conversion](../protocol-conversion/spec.md) for a supported conversion
pair and an eligible integration. It must not infer a conversion, chain
conversions, or silently change the request protocol.
Model protocol availability follows configured provider endpoints and declared
conversions under [endpoint resolution](../integrations/spec.md#endpoint-resolution),
not a per-model qualification whitelist.
Known provider integrations identify one service product and fixed destination
set, including regional alternatives as distinct integration IDs. The derived
`tmax-gateway` integration is the only exception; see
[Gateway provider](#gateway-provider). Local provider names remain arbitrary;
neither their spelling nor a catalog default may choose a different region or
billing product.

Team administration, remote gateway sharing, subscription purchase/cancellation,
and payment execution are outside this product scope. Selection must stay within
user-configured candidates; inferred global cost optimization and hidden replay
after upstream execution are excluded. The product must not bypass provider
client restrictions or represent a subscription as unrestricted API credit.
There are no local client accounts, roles, permission groups, or per-agent model
allowlists. This is one person's tool, not a multi-user gateway. Native agent
model roles are configuration settings, not access-control roles.

tmax must not provide an uninstall feature or a dedicated uninstall workflow.
Existing stop, autostart, Agent-configuration restoration, and secret-cleanup
operations retain their independent meanings; none implicitly performs the others
or removes the program. Users may use their own calling agent to uninstall it.

## Configuration authority

tmax owns one personal configuration at `~/.tmax/tmax.toml`, independent of the
calling agent and working directory. All tmax-owned persisted data, caches,
logs, protected secrets, session bindings, and recovery records belong under
`~/.tmax`; ordinary request history remains in memory. The separate
[error log](../diagnostics/spec.md#persistent-gateway-error-log) retains bounded
failure details locally, and the [usage ledger](../usage-analytics/spec.md#usage-ledger)
retains bounded, content-free usage records.
Agent actual configuration and Agent-owned credentials remain in their
locations. Platform startup registration is an external integration, not a
second tmax data directory.

CLI operations must cover every supported setting without requiring the user
or calling agent to write TOML, JSON, YAML, or another configuration document.
Web operations edit the same desired state. TOML is the persisted representation,
not an input task the caller must complete. Optional manual edits remain possible;
writes must detect concurrent changes and preserve unrelated settings and comments.
The [configuration contract](../configuration/spec.md) owns location, field syntax,
validation, and the separate persistence, reload, and Agent-application boundaries.

Ordinary configuration contains secret references, not secret values or login
tokens. Usage observations, health results, retained conversation destinations,
and applied-state records are runtime state, not another source of desired
configuration. Neither runtime state nor a models.dev refresh may rewrite user intent.

An Agent's actual configuration is a managed target, not a second authority. tmax
must not provide Agent-to-tmax import of providers, models, settings, or
credentials. Inspection is read-only and limited to configuration scope,
compatibility, safe change previews, and ownership or namespace guards; later
edits in those files must not flow back into tmax. Session discovery is a
separate capability that reads
Agent session stores and returns bounded metadata; it does not import
configuration, credentials, or routing state. Copying a selected Agent session to
another Agent target under the [session contract](../sessions/spec.md) is
likewise a native session copy, not configuration import.

Executed CLI/Web configuration changes save desired settings and activate the
entire current valid file when the service is running. This includes earlier
manual edits that were pending. Manual edits alone do not activate anything;
explicit reload or a subsequent executed management edit is the activation point.
The operation and its optional dry run must disclose the full change from loaded
state, not only fields named by that command. Invalid activation retains the
prior active snapshot and reports the file as not active. Cold startup must reject
invalid current configuration. Native agent application remains separate;
saving or reloading tmax configuration must not silently rewrite agent
configuration files. An explicit session import is a separate native operation.

An invalid saved configuration must have an explicit CLI recovery path that does
not require authoring a replacement document. Reset is a last-resort operation
only for an existing invalid file: preserve its exact bytes in a current-user-
restricted plaintext recovery artifact before replacing desired settings with
empty configuration. Report lost desired selections and resulting access
revocation. Do not change actual files, sign out, delete stored secrets, discard
prior recovery information, or move old sessions to another destination. Recovery
artifacts remain inspectable without exposing secrets and are retained until
explicitly discarded; resetting does not authorize replay of rejected content.

### Backup and restoration boundary

tmax must not provide built-in backup bundles, configuration history snapshots,
or cross-machine synchronization. Invalid-file recovery and restoration of
tmax-managed Agent configuration are not backups of a complete working
installation.

Guidance for external system backups must identify `~/.tmax` as the tmax-owned
state boundary. A consistent file copy requires stopping the daemon service
and all other tmax writers; copying only `tmax.toml` is not a complete backup.
Secret-bearing backup copies require the same protection as their source.
Secret and credential-bearing recovery files contain plaintext; copying them
does not encrypt their contents. Backups must retain the source's current-OS-user
access restriction. An Agent's actual files, Agent-owned credentials, and OS
startup registration are outside that directory.

Restoring external files does not verify credentials, restore upstream account
state, or establish that actual Agent settings still match. Startup must validate the
restored authority normally and retain unknown or unavailable evidence where
dependencies cannot be established. OS-account file restrictions and Agent file
paths
may prevent reuse on another machine. tmax must not promise portable recovery,
replay requests, or overwrite current Agent settings as a side effect of startup.

## Providers and authentication

A user must be able to add, name, inspect, disable, reauthenticate, and remove a
user-managed provider. Each such provider represents one independently managed
upstream access instance, with one authorization configuration, an integration
type, endpoints, native protocols, and provider-owned models. Separate access
instances may use the same service or account; distinct local IDs or credentials
do not establish separate accounts, subscriptions, or allowances. A different
account requires another provider, not a nested account or a second credential
resource. The derived gateway provider `tmax` is not user-managed: it is owned by
the [gateway](#gateway-provider) and its lifecycle belongs to
`gateway configure`/`gateway remove`.

Each provider must have a unique user-editable local ID and a separate display
name. The local ID qualifies model references and is independent of the optional
models.dev catalog-provider ID and integration type. Several providers may share
one catalog entry without sharing credentials, subscription data, or model priorities.
Catalog behavior is defined in [Model catalog](../model-routing/spec.md#model-catalog).

Provider creation must begin with selecting provider metadata from models.dev,
or choosing explicit custom setup when no suitable entry exists. Selected metadata
supplies defaults for the provider and its models; the user must be able to override
supported fields at provider or individual-model scope without re-entering the
complete definition. The metadata selection, local ID, and authentication are
separate settings. Setup must show inherited values, local overrides, and the
effective result, with an action to remove an override and restore inheritance.

Custom setup must expose locally supported integration choices without requiring
a catalog entry, catalog download, credentials, or a running gateway. Each choice
must identify its stable integration ID, native protocols, base-URL convention,
required setup fields, supported authentication methods, and eligible
[conversion pairs](../integrations/spec.md#protocol-conversion-eligibility).
These declarations do not verify an endpoint or grant a subscription entitlement.

Endpoint selection follows the shared
[endpoint-resolution contract](../integrations/spec.md#endpoint-resolution).
Known services use one integration-owned fixed protocol map for direct
configuration and gateway forwarding. Custom services use explicit per-protocol
bases within the same provider. A catalog URL is not universal protocol support;
missing endpoint configuration remains unavailable.

Setup must accept a custom ID or suggest the catalog-provider ID when available.
If that suggestion is already used, it must suggest the first unused numeric
suffix starting at 2: deepseek, deepseek-2, deepseek-3. Disabled instances still
occupy their IDs. An explicitly entered duplicate must be rejected, not silently
renamed. Creation must enforce uniqueness even for concurrent submissions.
Custom providers without a catalog entry require an explicit local ID.

Adding or removing instances must never renumber others. Changing a display name
must not change model references. An explicit local-ID rename must update
dependent configuration references together, without compatibility aliases or
retargeting established sessions. A collision must leave the existing references
unchanged. Alias here means the chosen local ID, not a separately managed object.

Authentication is configured inside the provider. Login sessions and API keys
must not require separate account, connection, or credential resources. Each
provider has one active authentication method. Login authentication declares a
login source; missing authentication is valid setup but cannot serve inference.
Upstream user/workspace identity is optional metadata, not a setup prerequisite.
Authentication method and billing are independent. Automatic creation or rotation
of upstream API-key secrets is excluded; the shared local gateway key follows
the [model-gateway lifecycle](#model-gateway).

Replacing a key for the same upstream identity preserves the provider. Adding
independently selectable access creates another provider. Different authorizations
may share one upstream billing identity; the number of local providers must not
be used to infer subscription count or multiply an allowance.
A credential update for a named provider needs no separate account declaration.
If upstream identity cannot be established, it remains unknown.
Credential changes invalidate prior authentication and quota observations.
They must not enable continuation of an old conversation without evidence that
the original authorization and destination remain safe to use.
A known different identity requires a separate provider.

Login authentication and API-key authentication must be separate workflows:

- Login must use a supported provider or native-agent sign-in flow. tmax must
  show which application owns the resulting session and refreshes it, when that
  flow changes active native authorization, and which shared consumers it affects.
  Cancellation or failure before any native change must preserve existing
  providers and selections. If native authorization changes before identity
  validation or local commit completes, or an interruption leaves that effect
  unknown, report the partial or uncertain outcome and affected scopes.
  Retaining old configuration is not proof that old authorization survived.
  Block affected tmax-managed use until the selected authorization is reestablished
  through a qualified recovery flow. Direct native consumers may already be
  affected and must not be described as protected by that block.
  A known different identity must not be committed to the existing provider.
  Promise unchanged native authorization only for a qualified isolated or staged
  flow; otherwise disclose the switch and recovery boundary before sign-in.
  If the native effects or a safe recovery boundary cannot be qualified, block
  that sign-in path rather than invent token copying or an automatic rollback.
- API-key setup must accept a supplied key or a supported secret reference.
  Signing in to a provider website to create a key does not make this provider
  login-authenticated. Replacing a key for the same upstream identity must preserve
  the local provider identity and show affected agent configurations and gateway routes.

A credential must have one refresh owner. tmax must not copy one refresh token
into multiple independently refreshing agent stores. Native-agent sessions may
remain native-agent-owned. A gateway route may use such a session only through an
explicitly supported forwarding contract. Technical token readability is not
proof of credential portability or permitted use.
The [provider-specific contracts](../integrations/spec.md#provider-specific-contracts)
own authentication methods, supported login sources, and consumption conditions for each
service product. A native command named `login` may only store an API key; its command
name does not determine tmax's authentication method.

Provider inspection must follow the [diagnostics contract](../diagnostics/spec.md):
configuration, authentication, model reachability, and quota freshness are
separate facts. Checks must disclose their scope and evidence; any inference
probe requires an explicit action with its cost risk shown before execution.

Disabling a provider must stop its new tmax-managed use without disabling other
instances of the same service. It must identify direct agent configurations that
must be changed; it is not upstream credential revocation. Removal must identify
affected agent configurations and gateway routes before applying changes. Stopping
agent configuration management, deleting a local credential, signing out, revoking
an upstream key, and cancelling a subscription are distinct operations. tmax must
not silently perform one as a side effect of another.

Removal must be rejected while the resulting configuration contains references
to the removed provider, model, model alias, or login-source target. Show
those references and let the user explicitly remove or replace them before
retrying; do not cascade-delete dependents or select replacements automatically.
Removing a provider leaves the Agent's actual files and stored credentials
untouched. The result must identify retained secret references and affected Agent
targets,
including direct access that can continue outside tmax. Local-secret deletion is
a separate explicit action and must reject references still used by desired or
loaded configuration. Deleting a stored key does not revoke copies held by agents
or the upstream service.

### Login source selection

The [CLI authentication contract](../cli/providers/authentication/spec.md)
owns command operands. Non-executable source-selection contract:

```text
on requested provider sign-in:
    if an explicit login source was supplied:
        source = supplied source
    else if the provider has configured login authentication:
        source = saved login source
    else:
        block before effects; report missing source and supported choices
    if source or its configuration scope is unsupported:
        block this source; do not choose an alternative
    use source's supported sign-in under the authentication failure boundary
```

No source is inferred from a provider ID, metadata, installed Agents, or an
ambient login. tmax is a source only when explicitly selected or already saved
and supported by the integration. A source change must not reuse a session
reference from the previous source. Native credential stores and refresh
responsibility remain with the selected source; this is not credential import.

### Credential refresh coordination

For a login session whose refresh owner is tmax, all consumers must share at most
one refresh in flight for the same authorization generation. This includes
concurrent inference and observation operations and separate CLI/service callers.
A refresh has its own finite deadline under
[Transport deadlines](#transport-deadlines); it must not inherit an unlimited
inference lifetime or hold other callers indefinitely.

Publication must compare the provider identity, authorization generation, and
credential revision captured before refreshing. Re-login, logout, removal,
authorization replacement, or another committed credential change invalidates
the old publication. A late result must not restore revoked access or overwrite
new credentials. Waiters receive the shared result only while their captured
authorization remains applicable; a failed refresh is not successful access.
Cancelling one waiter must release that waiter without cancelling work still
needed by others. Refresh coordination must not introduce periodic refresh work,
retry loops, or replay of an inference request already dispatched.

Native-agent-owned refresh remains with that native owner. tmax must use its
qualified operations rather than copy refresh tokens or introduce a competing
refresh owner.

## Billing, quota, and renewal information

A subscription-backed provider must contain its subscription information, with
at most one subscription per instance in this product scope. Two OpenCode Go
subscriptions are two providers, such as opencode-go and opencode-go-2, with
separate authorization, quota windows, and renewal dates. The product must not
require a separate subscription resource or linking workflow. An API-billed
provider must show applicable usage or balance without inventing a subscription.

Subscription information may be entered before authentication is configured.
Replacing a key for the same upstream identity, signing out, or clearing
authentication must preserve the provider and its subscription information.
Missing authentication may make observations stale; it must not imply that a
subscription ended. Removing a provider removes its local settings and subscription
information without affecting other instances or cancelling the upstream subscription.

Upstream user/workspace identity must scope billing observations when known.
Unknown identity must remain unverified. Authenticating as a different upstream
identity must create a separate provider rather than silently retaining another
identity's plan or quota. Multiple agents or routes using one provider must not
duplicate its allowance; separate local IDs do not prove separate billing scopes.

The provider detail view must include plan name, billing period, renewal or expiry
date, recurring charge and currency, and auto-renewal state when known. These
fields may come from a supported provider source or explicit user entry.
Cross-provider overviews must retain instance IDs and known upstream billing
scope; grouping by service is a view, not a parent resource. A prepaid API balance
must remain a balance. Credential expiry, quota reset, and subscription renewal
must be separate dates.

Every quota or balance observation must identify its provider instance, upstream
billing scope when known, source, retrieval time, coverage, unit, and applicable
window or reset condition. A value must distinguish fresh, stale, unavailable,
and manually entered information. Unavailable is not zero, and unknown auto-renewal
is not disabled auto-renewal. Different billing scopes, windows, currencies, model
pools, or units must not be added into a misleading total.

Provider-reported upstream account usage and gateway-observed usage must appear
separately. Local observations must not be presented as an official bill or used
to invent remaining subscription quota. The [diagnostics contract](../diagnostics/spec.md)
owns direct/gateway observation coverage, incomplete usage, and retained-history limits.

Gateway-observed usage may be retained by the
[usage analytics contract](../usage-analytics/spec.md). A locally computed cost is
an estimate at a stated effective price: it must name its source, currency, and
unpriceable usage axes. It must not be presented as a settled charge, added to
provider-reported charges or subscription charges, or summed across currencies or
billing scopes. Unpriced usage must not contribute a fabricated zero. A retained
allowance reading is dated display evidence; it neither extends a quota
observation's applicability nor becomes routing, admission, or guard evidence.

A custom provider may declare one local [usage source
plugin](../usage-analytics/sources/spec.md) for display-only provider-reported
allowance evidence. It is not a provider integration, subscription,
quota observation, routing input, or bill; a missing or failed source leaves
inference and existing routing unaffected.

A provider dashboard is not a machine-readable usage API. When no supported
query exists, tmax must provide an explicit unknown state, a provider dashboard
link, and optional user-maintained subscription information. The product must
not scrape browser sessions or collect website passwords to fill these gaps.
Quota refresh failure must not disable otherwise usable inference access or
invalidate another provider instance's observations.

Quota observations affect candidate eligibility only through the [qualified
evidence rules](../model-routing/spec.md#selection-and-continuity).
The [vision](#vision) permits user-defined priority rules over quota, reset, and
price information. Such observations must not invent a rule or rewrite the user's
configured priorities or schedules; evaluating a configured rule changes its
effective result, not the user's intent.

Supplier billing controls remain in the supplier's console. tmax must not manage,
query, or mirror subscription add-on wallets, Extra Usage switches, member budgets,
or spending-cap settings, nor create unknown-state fields for those excluded
features. This does not remove subscription information, quota observations,
renewal information, or an API-billed provider's supported balance query.

Paid continuation is only an upstream billing fact, not a tmax feature: exhausting
included allowance need not stop requests or further charges. A brief provider
note and console link are sufficient; tmax does not promise a spending ceiling.
Confirmed blocked quota access automatically suspends the affected provider under
the [routing lifecycle](../model-routing/spec.md#automatic-quota-suspension), with
automatic quota-only recovery checks and an explicit manual resume. An optional
provider `quota_guard` may also choose to stop new selection at an exhausted or
rate-limited included-allowance window under that routing contract; it is a
user policy, not a spending ceiling or proof of upstream denial. Routing follows
admission evidence, not a model of the supplier's billing controls.

## Rule-driven priorities

Users must be able to declare scoped rule inputs and create, replace, order,
enable, disable, inspect, and remove finite priority rules through the CLI.
Rules belong to concrete models, not another account pool or a model
alias's private override hierarchy. [Model selection](../model-routing/spec.md)
owns predicates, ordering, calendar fallback, and continuity.

Quota and reset-announcement rules must use declared, dated inputs rather than
guess facts from a model name or a subscription label. User-entered information
must remain distinguishable from fetched evidence. The
[input contract](../model-routing/inputs/spec.md) owns source selection, explicit
recording and refresh, freshness, replacement, withdrawal, and supported sources.
Input definitions are desired configuration; their observed values are runtime
facts and must not be copied into the configuration document.

Automatic acquisition is an explicit per-input choice while the local service
is running. It must not create another daemon, start the service, perform
interactive authentication, or make inference wait for a network refresh.
Without a service, explicit refresh and recording remain available, and
automatic acquisition is visibly paused. Status and selection previews remain
effect-free. Disabling acquisition must not extend an existing fact's validity.

Changing a rule or publishing an input changes future priority evaluations,
not actual files, candidate membership, or a retained conversation destination.
Direct configuration may inspect the current ranking, but changing its selected
concrete model remains an explicit operation. The same captured inputs used for
selection must explain the outcome, including rules skipped for unavailable
facts; later observations must not rewrite that historical explanation.


## Agent configuration

The user must be able to discover or explicitly locate an Agent target and
inspect its Agent, version, profile, effective configuration locations,
and configuration scope. Detection must be read-only. It must not create tmax
providers from an Agent's actual settings or collect existing Agent credentials.

For each target, the user can configure named provider entries, their
model choices, a default model with an optional reasoning effort, and any model
roles. An entry references exactly one provider. A direct entry references
any provider other than `tmax` and selects that provider's concrete models. A
relayed entry references the derived [gateway provider](#gateway-provider) `tmax`
and selects its public route names.
Both kinds may coexist in the same target. There is no target-wide operating mode.
Unsupported multi-provider actual configurations must be explained, not silently
collapsed to one provider. Defaults and model roles identify both the entry and
its model. A default effort is model-scoped: for DSH, pi, OMP, and OpenCode it is a
caller-facing name the selected model declares and the tool can represent; for
Codex and Hermes it is a verbatim native value tmax does not validate. tmax must
not invent universal role or reasoning-level names, synthesize a default effort,
or treat a capability declaration as a default.
These choices control actual configuration and model pickers, not gateway permissions.
Alias continuity belongs to the shared alias definition under
[Model selection](../model-routing/spec.md#selection-and-continuity).
A target may be registered before its model set or default is complete, including
when it is needed as a login source. Missing setup is an explicit unavailable
state, not a new draft resource. Any declared references must resolve. Agent
application remains blocked until its required selections, credentials, and
compatibility are established; incomplete targets do not block standalone gateway use.
For OpenCode, selecting a default is optional: adding provider models preserves
the Agent's current default unless the user explicitly changes it. An unverified tool
version is advisory under the [integration contract](../integrations/spec.md#support-contract).
Model addition, removal, and default selection are distinct requested changes;
tmax must not infer them from a generic request to switch or optimize access.

The default model and the default effort are independent managed fields. An apply
writes only the fields the current expected configuration declares: a missing
default model produces no default write, and a field tmax never managed keeps the
Agent's current value exactly. Settings tmax does not configure remain
unmanaged even when they live in the same actual entry, object, or model
reference. A configured effort that the selected model cannot represent, or that
the target tool cannot express, blocks application before any file write and
reports the available names. Removing an effort from the target stops managing it;
the next apply removes that managed field, and the retained single-level snapshot
can restore its previous value. When the Agent's format encodes the model and its effort in one
composite value, removing only the effort leaves the current composite value in
place until the model reference itself becomes unmanaged or changes; clearing the
default removes that managed composite field.

Direct model selections must resolve to a specific qualified model and therefore
its provider's authorization. Adding another instance must not switch direct
selections or established gateway sessions. Dry runs of alias candidate
changes must show effects on future selections and any existing sessions that
will be blocked under the [continuity rules](../model-routing/spec.md#selection-and-continuity).
A native account switch must show affected targets and credential scope.

When an agent shares an active account across a profile, process, or server,
tmax must expose that scope and detect conflicting account selections. It must
not promise per-project or per-session isolation that the native agent cannot
provide. It must block incompatible selections and explain whether supported
separate Agent configuration scopes or gateway routes can provide the requested
separation.

The Agent configuration view must report the target's applied state from its
retained managed record: unknown when the scope is unavailable, not applied when
no record is retained, and otherwise that record's state (for example awaiting
Agent reload or recovery required), together with any blocker for the requested
operation. It must also report whether the target's expected configuration is
unapplied, from the target revision comparison rather than from the Agent's
files. It must distinguish expected configuration from the running Agent's
effective configuration. Higher-precedence settings and unmanaged fields must be surfaced
and never claimed as active. A later edit to a managed field is not a separate
state; the next authoritative apply overwrites it.

Application state and runtime verification must be presented separately under
the [diagnostics contract](../diagnostics/spec.md). Applied files are not proof
of running-agent use; missing gateway traffic is not proof of bypass.

Support is scoped to an agent version, target, provider entry, authentication
method, protocol, and model capability. Explain unavailable combinations before
changing files. Requests must use the configured concrete model or an eligible
candidate of the selected model alias; failure must not select an unconfigured
model, provider, credential, or billing product.

### Harness configuration flow

The DSH in-context page presents every declared Agent target as a **Harness**.
The name identifies that target; it is not a second resource, and declaring,
editing, applying, and restoring a target stay in the `agent` command family.
The page supports two separate explicit steps:

| Step | Required behavior |
| --- | --- |
| Choose models for a Harness | Add or remove selected models in that target's expected configuration only. It writes no actual configuration, resolves no credential, and applies nothing. |
| Apply a Harness | Run that target's own apply as an explicit, previewed operation. Each Harness is applied independently; there is no target-wide or page-wide apply. |

A Harness is **unapplied** while its expected configuration differs from the
target revision captured by its last successful apply, when no apply has
completed, or when its retained managed record represents an incomplete write,
recovery-required state, or restore. `待应用` (unapplied) is this
desired-versus-applied revision flag; it is not a native pending change, merge,
or per-field difference, and it never blocks the next apply. A completed
successful apply makes the Harness current.

Apply remains the authoritative operation under
[Agent provider configuration](#agent-provider-configuration): last writer wins
for tmax-managed actual configuration, unmanaged fields stay, and the target's
single-level restore snapshot is retained. Applying one Harness never writes
another Harness's actual configuration.

## Agent provider configuration

A direct entry configures inference to its selected provider. No running tmax
server is required on that inference path. Supported on-demand secret
resolution may require the installed tmax CLI; disclose that dependency. A
relayed entry uses the gateway listen address and shared gateway key. Applying it
requires an explicitly started, ready listener; application must not start it.
Adapters supply the model list through supported discovery or static
configuration. Saving settings and choosing a model never start the gateway.

Every Agent application must support a redacted dry run showing target files,
credential handoff, affected model selections, and reload or restart requirements.
The actual operation must preserve unmanaged settings. Where the Agent's own
protected storage or references are supported, tmax must use them instead of
embedding a secret into ordinary configuration. Dry-run output and execution
results must disclose any plaintext credential handoff to the Agent's protected
storage.

An apply operation is authoritative for tmax-managed actual configuration. It
reads the target's current actual inputs when it runs, then overwrites managed
fields and entries from the expected configuration, removes managed fields that
are no longer expected, and leaves unmanaged fields and containers alone. It does
not delete a container it cannot prove it introduced. It does not compare managed fields with an earlier apply and does
not treat later user edits to managed fields as a conflict; user confirmation is
consent to that overwrite. Cross-target file ownership and a foreign provider
name that tmax does not own still block before any write, as does an
unrepresentable setting. A previous
dry run is neither required nor a stored authorization. A failed multi-file
operation must report which changes were applied and either restore its own
changes safely or identify a recovery-required state. It must never report
partial application as success.

The user must be able to stop managing an agent's configuration or undo tmax's
managed changes. Restore is single-level: one retained managed snapshot per
target, captured immediately before the last successful apply and replaced by
the next one. Restoring returns tmax-managed fields
and entries to that snapshot, leaves unmanaged fields in place, and overwrites
later edits to managed fields. It is not a merge and does not preserve later
edits to managed configuration. Backups containing credentials must receive the
same protection as those credentials.

Stopping management removes the target from desired configuration without
rewriting its actual files or signing it out. A target referenced as a login
owner cannot be removed until that dependency is explicitly resolved. Removing
a target or one of its provider entries does not revoke the shared gateway key,
change the gateway's models, or stop the service. Existing actual settings may
continue to work. Offer restoration before removal, not as an implicit side
effect. Retain current-user-restricted plaintext restore information as the
target's single managed snapshot until a later successful apply replaces it; this
is recovery data, not expected configuration.

## Model gateway

The gateway serves compatible local clients independently of Agent
configuration management. No registered agent target or client record is required.
It exposes one shared model list derived from enabled provider models and
alias definitions under their served protocols, not another publication or
permission list. An Agent's model picker can show a subset without
restricting requests to the gateway. Runtime requests do not create configuration.

The first gateway start must be explicit. Once started, it runs in the background
independently of the launching terminal or Web session. Opening management,
saving settings, or applying actual Agent configuration does not start inference.
Closing the browser does not stop it. User-login autostart is enabled by
default once the gateway is configured; an explicit disable is the opt-out.
Startup uses the current user's secret files. Missing or unavailable
credentials produce an actionable blocked state, not false readiness.
The [supervised-service contract](../service/spec.md) owns native process recovery,
explicit-stop suppression, platform limits, and migration from detached owners.
CLI and Web provide stop and login-start controls. Stopping reports
known affected targets and does not switch them to upstream access;
independently configured clients cannot be enumerated reliably.

Stop does not wait for in-flight work: it closes admission, cancels the active
requests as far as their transports allow, reports the interrupted set, and
never replays them. Admission and stopping must be coordinated so a successful
stop cannot interrupt a newly admitted request. There is no background drain
queue and no separate force path. Stopping does not change the autostart setting.

Agent application state and gateway availability are independent. A stopped or
blocked listener leaves native gateway configuration applied but unavailable;
it must not be reported as an unapplied configuration or silently replaced with
direct access. Restart follows the configuration contract's startup validation
and checks required local credentials before reporting availability. An unavailable
upstream credential blocks its routes; an unavailable shared key blocks gateway admission.
Conversation bindings follow the
[continuity contract](../model-routing/spec.md#selection-and-continuity).

Concrete gateway mappings must be derived from enabled, authorized provider/model
configuration, using qualified `provider-id/model-id` public names. They do not
require another route resource. Concrete requests pin that model; unknown or
unavailable models must not cause registration, fuzzy lookup, or implicit fallback.

A model alias is one named route with declared protocols and a required
nonempty list of unique, registered qualified
`provider-id/model-id` references under
[Model selection](../model-routing/spec.md#model-aliases). Candidate-local settings
belong to that alias, not to independent candidate objects or a second model
lifecycle. The alias is not a new model, account pool, separate publication
resource, or protocol conversion resource.
The [multi-source example](../model-routing/spec.md#multi-source-model-alias-example)
shows different upstream IDs behind one request ID. Concrete gateway access still
needs no alias definition.

Matching protocol names are necessary but not sufficient. Before applying an
agent configuration, the product must check the known transport, streaming, tool-call,
reasoning, context, and conversation-state requirements of the selected agent
against the selected upstream. A known unsupported requirement must block the
configuration change or request with an actionable explanation. Except for a
[conversion pair's](../protocol-conversion/responses-messages/spec.md#declared-discards) declared
discards, the gateway must not strip unsupported fields to make a request appear
successful, fabricate tool results, or rebuild conversation history on behalf of
an incompatible client.

Support must be declared for the actual operations, not just a protocol family.
The shared [operation and resource-identity contract](../integrations/spec.md#supported-operations-and-resource-identity)
governs finite method/path support and requests identified only by an upstream
resource ID. Unknown operations and requests without a reliable original-target
binding must be rejected; a current default or alias selection is not
proof of resource ownership.

Forwarding must preserve request semantics, provider-required session identity,
stream event order, tool-call identifiers and results, upstream error meaning,
and available usage information, except where a declared conversion pair owns a
documented mapping and loss. Cancellation must end upstream consumption as far
as the upstream transport supports. Alias replacement, routing headers, and
authorized credential handling must not become an undeclared protocol
conversion.
A declared pair may exchange an encoded, destination-scoped reasoning replay
token that the client carries; the gateway must not store the token, synthesize
reasoning content, or redirect the token to another destination.

Native settings and requests own inference parameters except explicit model
effort maps and alias-candidate fixed reasoning effort under
[Request parameters](../model-routing/spec.md#request-parameters). Model maps are
gateway-only; direct native entries retain actual upstream capabilities.
Provider/model metadata remains capability information, not a selected effort,
sampling default, or generation budget. No provider-, concrete-model-, alias-wide-,
or agent-level arbitrary request-parameter override is introduced. Changing only
effort must retain the otherwise selected backend or reject before binding
publication and dispatch, never select another backend to satisfy effort.

Each in-flight request must keep its selected concrete or alias ID, provider,
model, and authorization. Configuration changes must expose their impact before
activation. Provider-issued conversation, response, file, or cache identifiers must
not cross authorization or endpoint boundaries. An agent that cannot safely resume
must require a new conversation or remain blocked; the gateway must not emulate
another provider's state store. Ambiguous failures must not trigger hidden
resubmission that duplicates billing or side effects.

One shared local key authenticates inference requests, including on loopback.
Every holder uses the same enabled concrete models and model aliases. There are no
client registrations, target allowlists, or permission grants. Model enablement,
configured candidates, native compatibility, and upstream credential requirements
still determine whether a request can run. The key neither identifies an agent
or conversation nor authenticates management or bypasses browser protections.

Native-login forwarding keeps local-gateway and upstream authentication distinct.
Agent-held tokens must not be persisted or forwarded to an arbitrary host.
Where an upstream requires native session identity, the integration must establish
that identity and use its matching provider credentials. It must not forward one
native session under another account. Missing identity support makes that path
unavailable; it does not justify a local client-permission system.

Initial explicit gateway configuration provisions one unpredictable key in protected
storage and saves its reference. Dry runs describe provisioning without generating
a secret or reserving a reference. Native application reuses this key through the
normal credential-handoff rules. Save, start, reload, model changes, and agent
registration do not rotate it. A missing key is reported, not silently replaced.

Explicit key retrieval supports independently configured clients. It delivers the
key only to the requested protected output or explicit local reveal surface under
the [shared-key command contract](../cli/providers/authentication/spec.md#shared-gateway-key);
ordinary inspection and result JSON never contain it. This is not a generic
upstream-credential export facility.

Explicit replacement updates the shared key reference. Activation rejects the old
key on subsequent requests; in-flight requests retain their captured credentials.
Report known Agent configurations needing reapplication and explain that manually
configured clients must update too. There is no overlapping-key grace period.
Replacing this local key does not change conversation identities or retained
upstream destinations; later requests must supply the current key.
Removing an Agent target never revokes this key. Removing gateway configuration stops its
use after dependencies are resolved; stored-secret cleanup remains explicit.
Failures distinguish provisioning, save, activation, and Agent application.
A generated but unreferenced key remains discoverable for explicit cleanup.

### Daemon service identity

One `~/.tmax` authority may have only one daemon service owner. CLI, Web, and
autostart must identify the actual service, its authority, process identity,
version, management compatibility, and current listener state before controlling
or reusing it. A PID, port, or stale ownership record alone is insufficient proof.
Concurrent starts must converge on one owner, not create independent writers or
conversation stores.

A repeated start of an already-running compatible inference listener must return
the existing process and actual state without restarting, reloading pending
configuration, or reapplying actual files. Starting inference on a compatible
management-only owner is an explicit listener start, not a second daemon.
The management interface must remain usable when inference is stopped.
When explicit stop operations leave both inference and Web stopped, the daemon
must cancel its owned background work and release ownership without waiting for
it. Automatic input acquisition then follows its existing no-service state. An
explicit restart recycles the daemon process, cancelling owned in-flight work,
releasing ownership, and starting the replacement process from the on-disk
executable so an updated binary serves; a Web listener that was running is
restored on the replacement. Exactly one owner serves before and after.

An incompatible service must be reported with the client and service versions
and an explicit stop/start recovery action; the new client must not issue
unsupported state-changing commands. Replacing the executable does not replace
the running service. Its normal stop protections still apply. An unidentified
process occupying the endpoint is a conflict, not a tmax instance to take over.
Identity or version mismatch must not trigger automatic restart, takeover,
termination, or alternate-port search. Recovery of an already-owned supervised
process follows the [service contract](../service/spec.md#recovery-and-readiness).
Recovery uses a CLI compatible with the running service, or its still-available
Web controls, to perform the existing explicit stops before starting the new
executable. If no compatible control surface is available, report that missing
prerequisite instead of claiming that the incompatible client's stop can work.

On Unix, the control socket pathname under the OS user's home must be
representable by the platform's pathname Unix socket API. An unsupported path
must produce an actionable `daemon_control_path_invalid` blocker before
daemon launch or owner locks, child creation, or service initialization.
Dry-run reports this known blocker without effects. A path-representation failure
is not endpoint occupation or an unidentified child-start failure. Do not
relocate the store, shorten the path, or choose an alternate control endpoint.

### Local request admission

The gateway must bound active requests, accepted request size, and request/response
buffers. When local capacity is unavailable, reject a new request immediately
with a distinguishable local-capacity result before upstream dispatch. There is
no request waiting queue or failover for local capacity rejection. A caller
decides whether to make a new request; rejection must not change priorities or
candidate eligibility.

Streaming must propagate backpressure instead of accumulating unbounded output
for a slow client. Enforce finite buffering even when an operation needs to
inspect a body; reject an over-limit request rather than truncate its semantics.
Client disconnect must release local resources and cancel upstream consumption
as far as the qualified transport permits. It must not imply that billing or
upstream execution stopped. Implementations must measure and document concrete
limits; this contract does not prescribe unmeasured tuning values.

### Transport deadlines

Connection establishment must have a finite deadline covering DNS, TCP, an
explicit outbound-proxy handshake, and TLS as applicable. Noninteractive
credential acquisition and tmax-owned refresh must have finite deadlines of
their own, including a peer that accepts a connection but never finishes its
response. Expiry must release the waiting operation and report the actual stage.
These deadlines do not prescribe a time limit for the user's interactive sign-in.

After inference dispatch, tmax must not impose a default total-generation,
first-token, or text-idle timeout. A reasoning interval without text is not
failure evidence. A connection or credential deadline must not remain attached
as an accidental lifetime limit on an established inference stream. Explicit
caller cancellation and qualified client/upstream deadlines remain observable.
Only explicit [request fallback](../model-routing/spec.md#request-fallback-and-failure-priority-override)
permits another attempt, before response delivery and without moving retained sessions.
Provider-qualified quota-denial inspection may have a finite pre-delivery
error-body budget under its integration contract. It must not become a timeout
for successful inference or change an unclassified response's bytes.

### Outbound network policy

All tmax-owned outbound network operations must use one explicit global policy:
direct access by default, or the configured HTTP/SOCKS proxy. This includes
inference forwarding, credential refresh, catalog retrieval, provider
observations, and public announcement acquisition. CLI and daemon execution
must use the same saved/loaded policy rules from the
[configuration contract](../configuration/spec.md).

tmax must not implicitly inherit `HTTP_PROXY`, `HTTPS_PROXY`, `ALL_PROXY`,
`NO_PROXY`, their lowercase forms, or system proxy autodiscovery. A configured
proxy failure must fail the affected operation rather than retry directly.
There are no per-provider proxy overrides or implicit destination bypass rules.
Proxy routing does not weaken TLS verification or authorize sending provider
credentials to another origin.

Changes affect newly started outbound work, not the route of an already-running
request. Optional dry runs and inspection show the effective nonsecret policy
and saved/loaded differences without contacting the network. The policy does
not rewrite native-agent networking or the networking of a delegated
native sign-in process; those boundaries must be disclosed, not claimed as
tmax-controlled traffic.

## Gateway provider

Gateway configuration must create one derived provider named `tmax`. The gateway
is a provider source: provider `tmax` appears in the inventory like any other
provider, and `apply` distributes it to Agent targets exactly like any other
provider under the [Agent provider configuration](#agent-provider-configuration)
rules. A user-managed provider has `source = upstream`. Provider `tmax` has
`source = gateway`. `gateway start` must not create or modify provider `tmax`;
it changes availability only.

`tmax` is a reserved provider ID. `gateway configure` must ensure provider
`tmax`: it must create the provider when absent and update it when present.
`gateway remove` must delete the provider after reference resolution. `provider
add`, `provider remove`, and `provider rename` must refuse `tmax` as
`reserved_resource` with exit 2; without a gateway the refusal names
`tmax gateway configure`, and with a gateway it names `tmax gateway remove`.

### Derived fields

The gateway must own every derived field. Users must not edit a derived field,
and provider operations must not accept an edit to one.

| Field | Derived value |
| --- | --- |
| `source` | `gateway` |
| `integration` | `tmax-gateway` |
| `endpoints` | The gateway listen address for every protocol |
| `auth` | Reference to the shared gateway key |
| `models` | The enabled route set |
| `enabled` | `true`; the provider must not be disabled |

The gateway provider's children must be the gateway's public route names only.
A child must never be a concrete `provider-id/model-id` reference. A route name
must not contain `/`. Concrete `provider-id/model-id` access must remain an
HTTP-level capability for unmanaged clients and must not be projected into the
provider. `tmax-gateway` is the only integration whose destination is local and
configurable; the [integration contract](../integrations/spec.md#gateway-integration)
owns that exception.

### Provider revision

The gateway provider has one derived provider-level delivery revision over the
listen address, the shared-key reference, and every enabled route. Every Agent
target that applies provider `tmax` must record the target-scoped revision it
applied, computed over the `route/protocol` pairs that target's relayed entries
select; the recorded revision and its comparison are therefore target-scoped, not
provider-wide.

A key replacement must name the affected targets and mark their applied entries
stale; it is the operation that returns a `rotation` block with
`affected_targets`. A listen-address change, or a removed or disabled enabled
route, marks the affected applied entries stale without a per-command
affected-target list: the evidence is the affected target's applied delivery in
`agent inspect`, `provider inspect tmax`, and `status --brief`. An added route
must not mark an applied entry stale, and a changed selection protocol is drift,
because the recorded revision hashes `route/protocol` pairs.

Staleness reasons are named, not merged: `listen_changed`, `key_rotated`,
`route_removed`, `entry_selection_changed`, `entry_references_missing_route`,
`gateway_not_ready`, `apply_incomplete`.

### Availability, delivery, and use

Availability, delivery, and use are independent facts. The product must report
them separately and must never collapse them.

| Fact | Values | Evidence |
| --- | --- | --- |
| Availability | ready, not ready, unknown | Gateway listener and shared key |
| Delivery, per target | current, stale, blocked, unknown, not_applied, not_configured | Recorded target-scoped revision versus the current delivery facts, and actual-file checks |
| Use, per target | unverified, observed | Agent-side evidence only |

A ready gateway must not establish that a target applied provider `tmax`. The
[diagnostics contract](../diagnostics/spec.md#independent-status-facts) owns the
presentation of these facts.

One brief status read must answer whether the installation is usable, which blocker
comes first, and what to do next under the
[CLI status contract](../cli/configuration/spec.md#status-and-brief). Detailed
status, gateway status, Agent inspection, and provider inspection must keep the
three facts separate. Repeated failures must be presented as one named condition,
not once per request; the
[failure aggregation](../diagnostics/spec.md#failure-aggregation) contract owns
that projection.

### Credentials and usage

Replacing the shared key must increment key generation and mark every applied
entry stale. The operation must name the affected targets. Removing an Agent
target or one of its entries must not revoke the shared key; [Agent provider
configuration](#agent-provider-configuration) owns that boundary. The gateway
provider is the only provider whose usage is observed rather than read. It must
have no upstream quota endpoint. Observed usage must never appear as a
provider-side balance, and unknown usage must stay unknown.

### Rules that always hold

| Rule | Contract |
| --- | --- |
| Ownership | The gateway is the only owner of provider `tmax`; no second source of route truth exists. |
| Derived models | The gateway provider's model set is derived and must not be edited directly. |
| Delivery path | `apply` is the only path from the inventory to an Agent target. |
| References | The gateway provider is never a model-alias candidate and never an effort-map or login source a harness could use to bypass the gateway. `auth.via = "tmax"` is the separate reserved tmax login-source namespace, not a provider reference, under the [authentication contract](../configuration/spec.md#authentication). |
| Route identity | A listed route is one name, one ordered candidate list, and its declared protocols. |
| Runtime use | A written file is not proof of runtime use; relayed use is proven only by Agent-side evidence. |
| Stop behavior | Stopping the gateway must not silently convert a relayed entry into direct access. |
| Allowance | One upstream access has one authorization and one allowance; routes must not create allowances. |
| Lifecycle | Only the gateway owns the lifecycle of provider `tmax`. |

## Local Web and CLI experience

The product name is **Gateway** (Simplified Chinese: **网关**). Navigation,
actions, CLI groups and flags, configuration fields, API paths, and diagnostic
codes use `gateway` consistently. Historical persisted names follow the
[configuration compatibility rules](../configuration/spec.md#format-and-authority).
Outbound HTTP/SOCKS proxies remain a separate networking concept.

The CLI is the primary product entrypoint. `tmax --help` must explain what tmax
can do and list its capability groups. Command help must explain purpose, inputs,
effects, important limits, and how to inspect the result. Help must be usable
without configuration, authentication, or network access. The caller chooses
commands and their sequence; no separate skill, assistant integration, or Web
session is required to complete a supported task.

Management commands return concise JSON by default, including failures and
partial effects. A human-readable format may be requested. Help and version
remain readable text. Ordinary results identify the requested change, affected
objects, and whether it took effect. Detailed reads expose configuration
differences and diagnostic evidence. Failures must report completed changes
and needed recovery; short output must not hide partial or uncertain effects.

Commands and help must describe user actions, not internal storage mechanisms.
Callers must not repeat facts already determined by a referenced object.
Use simple time units for CLI durations and explicit provider-entry choices.
The [CLI contract](../cli/spec.md) owns their exact syntax and result fields.

The supplementary Web interface must have these task-oriented areas:

| Area | Primary information and actions |
| --- | --- |
| Overview | Provider-instance problems grouped by service, agent configuration state, gateway health, stale quota information, upcoming known renewal dates |
| Providers | Metadata selection, local ID, inherited defaults, local overrides and effective values, authentication, model access, subscription or API balance, quota windows with their basis, units and reset evidence, and freshness |
| Models | Concrete qualified models with metadata overrides, capabilities, priorities and schedules; model aliases (presented as gateway entries) with public names, declared protocols, explicit candidate lists, and selection previews |
| Agents | Five supported Agents, Agent targets and provider entries, model choices, effective configuration, preview/apply/restore |
| Gateway | Listener lifecycle, shared key, gateway-entry list with readiness and next actions, authenticated published raw concrete-model IDs, continuity, health and request metadata |
| Usage | Gateway-observed usage reports with their period and coverage, allowance readings kept separate from observed usage, and evidence-bound insights |

The Web interface presents a Model alias as a **gateway entry**: the
client-selectable public route name by which one or more existing Models are used
through the gateway. This is a presentation label for the existing alias, not a
second resource, a copy of a Model, or a permission. A concrete Model must offer
an action that creates an entry with a default public name derived from the
Model's exact model ID (the model portion of its qualified reference); the user
confirms or edits that name before saving. If the default name is taken, the form
prefills a non-colliding suggestion and lets the user edit it; it never changes
the name of an existing entry. Saving an entry must not start the gateway, change
Agent actual configuration, or claim that requests can already run. The UI must
show the entry's next step — configure the gateway, start or reload it, use the
entry in an Agent target, or resolve a disabled entry or unavailable source — and
must distinguish the entry name from the raw `provider-id/model-id` ID, which
remains available to clients that call the gateway directly. The Gateway area
must list entries rather than only a publication count.

The Web interface must offer English and Simplified Chinese. An explicit valid
language choice takes precedence and persists locally as a language preference
only. Otherwise, select the first supported browser language in preference order:
`zh*` selects Simplified Chinese and `en*` selects English. If none is supported,
use the browser's primary language when supported, then fall back to English.
Unavailable preference storage must not impair management. Changing language
must not issue an operation or clear in-progress form values, including an entered
key, the selected task, preview, or revision guard. Provider/model/target IDs,
configuration field names, and raw JSON remain unchanged. Localized result status
and explanation accompany the unmodified raw result. CLI output remains English.

Provider creation and Agent provider/model selections are explicit operations.
CLI operations persist their own changes; they do not require a caller-authored
complete document. Sign-in, Agent application, and gateway startup remain separate
operations; saving declarations must not perform them.
Adding another provider instance must not silently replace an existing agent's
selected provider or default model.
Editing a model alias must not silently rewrite unrelated direct agent configurations.

Every supported management capability must be reachable through the CLI, including
metadata overrides, subscription fields, model schedules, alias candidate sets,
target selections, and recovery. The [CLI contract](../cli/spec.md) owns command
grammar, dry-run behavior, JSON output, and exit semantics. Web actions use the
same operations and result meanings, not a separate business model or parsed
human-readable terminal output. Provider sign-in may use its required interactive
flow. Management HTTP paths remain implementation details.

CLI and Web must expose the same next action for incomplete operations:

| Outcome | Next action |
| --- | --- |
| Provider saved without authentication | Sign in through the supported owner or supply a key; model and subscription editing remain available |
| Saved without a running service | Start explicitly when gateway use is wanted; direct Agent application remains independent |
| Saved but not active | Fix the reported cause and explicitly reload; a listener-address change requires restart |
| Invalid saved configuration | Inspect the validation error; correct supported fields through explicit operations where possible, or explicitly reset invalid configuration with protected preservation of the rejected bytes |
| Later edits to tmax-managed Agent fields | Run apply again; it overwrites managed fields from expected configuration and leaves unmanaged fields alone |
| Partial Agent application | Show changed and unchanged targets/files; restore the retained managed snapshot or issue a new operation based on current state |
| Native login changed authorization before failure or rejected identity | Show affected native/shared consumers and block affected managed use; reestablish the intended identity through the qualified owner, then inspect current state |
| Startup registration failed or drifted | Show saved intent separately from registration; explicitly set or clear gateway autostart through configure to reconcile this authority's registration |
| Applied but awaiting Agent reload | Perform the named Agent reload/restart; do not reapply blindly |

Results identify the requested operation, affected objects, completed effects,
blocking reason, and supported next action without exposing secrets.
Mutations support `--dry-run` on the same command. It describes current effects,
known blockers, and uncertainty without changing files, reserving resources,
reading secrets, signing in, or sending upstream requests. A normal invocation
executes directly after checking current inputs and constraints; no prior dry run,
confirmation token, approval receipt, or persisted plan is required.
An operation that only changes expected configuration may succeed without applying
actual files. An incomplete requested activation or application must not return
success. Recovery uses explicit authentication, autostart, reload, apply, and
restore operations, not a workflow engine or automatically scheduled retries.

### First usable agent

An empty installation must support the following complete task through ordinary
CLI operations, with equivalent Web capabilities. This is a documented path, not
an enforced sequence, wizard, persisted plan, or background setup job. The calling
agent chooses operations from help and current state.

1. Discover capabilities through help and inspect current state under `~/.tmax`.
   Missing configuration is empty setup, not a request to write a starter file.
   The first configuration mutation creates valid persistence automatically.
   An existing invalid file is reported with its recovery options, not silently
   replaced by an empty configuration.
2. Add a provider from catalog metadata or explicit custom integration settings.
   Local integration discovery must work without catalog access. Discover or
   explicitly locate the Agent target and register its Agent and scope.
   A target needed as a login source may exist before models or a default are set.
   These declarations must not sign in or write actual files.
3. Supply a key through protected input or invoke sign-in through the selected source.
   Show local credential readiness separately from upstream verification.
   Cancelled or failed actions retain saved definitions for subsequent operations;
   actual-file effects follow the authentication failure boundary. Unknown quota or
   renewal must not block otherwise qualified access.
4. Register concrete models and add the target's provider entries and
   selected models, default, and model roles through CLI operations. Inspect a
   requested concrete model or alias for the target before choosing its default;
   do not infer a selection from the Agent or model name. Direct entries need
   no gateway or model alias. Relayed entries select public route names, so each
   selected route must be defined; schedules remain optional.
5. For gateway use, explicitly configure, start, and validate the listener. Apply the target's
   expected configuration as a separate operation, optionally preceded by its
   dry run. Report written changes, outstanding Agent reload, and runtime
   evidence separately. The user or calling agent may perform the named Agent
   reload; tmax does not do it silently.
6. Inspect the result. An inference probe is a separate explicit operation with
   its cost risk disclosed, never an automatic setup step. Configuration success
   and model discovery do not prove a working tool-call conversation.

Unsupported combinations must identify their missing prerequisite before Agent
application. Incomplete providers or targets remain inspectable and editable
through CLI operations. Neither surface requires authoring a configuration
document, importing Agent credentials, or inventing a workflow record to resume.

Gateway-only use omits Agent target registration and application. Configure upstream
access and models, configure and start the gateway, and explicitly retrieve its
shared key for the user's client. No client record or permission assignment is needed.

### Local access and secret protection

Management and gateway listeners must remain loopback-only. The Web interface is
a local visual equivalent of CLI operations: it has no login, pairing flow,
management password, or authenticated browser session. Local processes with
access to the listener are trusted; this is not isolation from other OS users
or hostile local software. Remote access and reverse-proxy publication are unsupported.

No-auth management must still reject untrusted Host and Origin values, including
DNS-rebinding and cross-site requests. Management reads must be side-effect-free;
mutations must require same-origin request checks and a non-simple request format,
not a link or cross-origin HTML form. Do not enable permissive CORS. These are
browser-request protections, not a user authentication workflow. The browser must
not persist secrets in local storage or return them through ordinary read responses.
Explicit shared-gateway-key reveal is a separate same-origin user action, not an
inspection response; it must not cache or log the key.

tmax-owned API keys and credential-bearing recovery bytes are plaintext files
under `~/.tmax`; ordinary configuration stores references, not key bytes. Unix
files use mode `0600` and directories use mode `0700`; Windows uses an owner-only
ACL. These permissions restrict access by other OS accounts, but do not encrypt
files or isolate processes running as the same user. The [configuration contract](../configuration/spec.md)
defines storage and desired configuration versions.
Credential bytes must never appear in argv, environment variables, stdout, logs,
ordinary configuration, or ordinary inspection.

Unsupported storage-format records are rejected and left unchanged. API keys may
be re-entered through the normal provider-key or gateway-key operation. Native-owned
credential stores follow the explicit credential-handoff rule and are not
imported into tmax.

The [diagnostics contract](../diagnostics/spec.md) owns operational evidence,
request-history coverage, and cleanup. Status reads and ordinary error details must
not expose provider secrets. The separate persistent error log may contain raw
upstream errors under its stated access and content boundaries. Provider URLs must
not be taken from inference request input, and credential-bearing redirects to another
origin must not be followed.

## Acceptance boundary

Product acceptance requires all of the following, with real supported agent
versions and provider-authorized credentials where a provider request is needed:

1. Keep two OpenCode Go subscriptions as separate provider instances with custom
   or automatically suggested unique IDs, independent authentication, subscription
   details, quota observations, and renewal dates. Changing one must not alter the
   other. Authentication and entitlement follow the
   [OpenCode Go contract](../integrations/opencode-go/spec.md).
2. Record subscription details within a provider before authentication is set up.
   Preserve them across same-identity key replacement and sign-out. Show API-billed
   access without a subscription. Multiple targets, routes, or authorizations for
   one upstream identity must not duplicate its quota or inherit another identity's observations.
3. Configure and restore each of Codex, pi, omp, OpenCode, Hermes, and DSH without
   overwriting unrelated configuration or another target's files.
4. Use a direct provider entry while tmax is stopped, and a relayed entry while
   the browser is closed. Configure both entries in one supported Agent target.
   Serve an independently configured client without registering any agent target.
5. Complete streaming output and a tool-call round trip for each advertised
   agent/protocol route, natively or through a declared
   [conversion](../protocol-conversion/spec.md), and return that protocol's shape.
   Reject an undeclared protocol mismatch before upstream inference.
6. Expose an expired login, revoked key, unavailable upstream, stale usage source,
   and exhausted quota as distinct conditions when the upstream evidence permits.
7. Reject invalid shared gateway keys, unavailable models, and untrusted cross-site
   management requests without leaking credentials or conversation content.
   Valid shared-key holders see the same model list; Agent picker subsets do not
   impose request permissions. Open the Web interface without login or pairing.
8. Explain unknown quota and renewal information, and keep gateway observations
   separate from authoritative provider balances.
9. Preserve a running request's provider and authorization during a route change,
   and prevent unsafe reuse of upstream conversation state across identity changes.
10. Resolve deepseek and deepseek-2 independently against the same catalog entry.
    Exercise custom IDs, automatic suffix collisions, rename collisions, and
    reference updates without renumbering instances or retargeting sessions.
    Reject conflicting direct selections within a shared Agent configuration scope; dry runs
    and actual results identify all targets affected by a requested shared-scope switch.
11. Exercise the [model-selection acceptance boundary](../model-routing/spec.md#acceptance-boundary):
    catalog refresh, instance-qualified IDs, explicit alias candidate lists,
    schedules, and conversation continuity.
12. Edit expected configuration through CLI, Web, and the text file without creating
    competing authorities. Detect concurrent edits; keep credentials and runtime
    observations out of ordinary configuration. Inspect Agent actual configuration
    without importing providers, models, settings, or credentials or changing it.
13. Keep an explicitly started gateway running after its launching terminal and Web
session close. Exercise opt-in login startup with missing or unavailable
credentials; do not claim readiness or add a fallback.
    Stop cancels in-flight requests and reports interruption; no separate force path.
    Preserve retained conversation destinations across a normal stop/start.
    An unrelated direct-configuration edit must not retry failed startup
    registration or fail solely because registration drift remains. Explicit
    autostart controls reconcile tmax's registration without changing unrelated entries.
    Exercise the [supervised-service acceptance boundary](../service/spec.md#acceptance-boundary)
    for client-independent recovery, stop suppression, and platform limitations.
14. Create two providers from one models.dev metadata entry without duplicating
    its complete definition. Override provider and individual-model fields in one
    instance, restore inheritance by removing overrides, and leave the other
    instance's settings, credentials, subscription, and routing preferences unchanged.
15. Map a concrete model directly into each supported agent configuration without
    requiring a model alias. Expose concrete gateway access from existing settings
    without storing redundant same-name routes or importing agent state.
16. Configure a scenario model alias with explicit candidates from two OpenCode
    Go instances and official DeepSeek. Require a nonempty, unique list of
    registered qualified models; arbitrary alias names confer no membership.
    Keep the agent-visible choice stable while new selections use eligible
    candidates and their exact upstream IDs. Model availability must precede
    Agent selection; no selection callback may be assumed.
17. Exercise the [configuration contract](../configuration/spec.md): persisted
    field validation, reference checks, explicit reload, saved/loaded/applied state
    separation, invalid-file startup, and concurrent-write rejection. Configure
    every supported setting through CLI operations without authoring documents.
    Preserve native request parameters except explicit model effort mapping or
    fixed candidate effort; never turn metadata capabilities into chosen request
    values. Select independently of effort, then validate only that backend;
    effort failure must not publish a new binding or choose a replacement.
18. Remove providers and targets only after references are explicitly resolved.
    Distinguish retained actual files and secrets from removed expected settings;
    stopping management must not silently sign out or revoke upstream access.
19. Provision and explicitly replace the one shared gateway key. Ordinary reads
    must not expose it; explicit protected delivery supports unmanaged clients.
    Reject the old key after activation, report known configurations needing
    reapplication, and distinguish save, activation, and Agent-application failures.
    Removing a target must not revoke the key or block independently configured clients.
20. Follow the [provider-specific contracts](../integrations/spec.md#provider-specific-contracts)
    for native login sources, key/product separation, unverified account identity,
    and scoped entitlement failures. Do not treat one agent's login or protocol
    support as universal cross-agent subscription access.
    Distinguish cancellation before native changes from failed or rejected login
    after a shared authorization changed; expose affected consumers and qualified
    recovery without claiming old authorization survived a failed local commit.
21. Complete the first usable-agent path without a model alias, an inferred
    model selection, or an automatic paid probe. Resume after cancelled authentication,
    a saved-but-not-active revision, or an agent awaiting reload without
    duplicating providers, overwriting unmanaged fields, or repeating completed writes.
    Discover custom integration choices without catalog access, and inspect a
    requested concrete model or alias for an unsaved Agent target without a
    placeholder model selection.
    Register a native login source before model/default completion without
    actual-file writes, implicit login, or gateway startup.
22. Follow the [diagnostics acceptance boundary](../diagnostics/spec.md#observable-acceptance):
    distinguish configuration from runtime evidence, explain historical decisions
    from their original revisions, and clear request history without losing
    conversation bindings or recovery information.
23. Follow the [CLI contract](../cli/spec.md) for offline capability help, optional
    same-command dry runs, direct execution without confirmation tokens, concise
    default JSON, and truthful partial/unknown outcomes. Web is never a prerequisite
    for CLI tasks and must report the same effects and recovery actions.
24. Use the same `~/.tmax` configuration and data from different calling agents and
    working directories. Caller identity does not create a new target or change
    which personal resources are managed. Keep Agent targets in their own scopes.
25. Configure and inspect quota and reset-announcement rules through explicit
    CLI operations. Exercise the [rule-input contract](../model-routing/inputs/spec.md#acceptance)
    and model-selection acceptance with supplied facts, not invented upstream
    availability. A high remaining allowance near reset and a pending announced
    reset can change new selections according to user rule order. A configured
    expensive-period schedule remains the fallback when no signal rule matches.
26. Withdraw or expire an input, change its source or authorization scope, and
    reject late conflicting publication. Only dependent priority rules lose
    their effect; no forecast restores quota or establishes unavailable access.
    Preserve fixed selections, retained sessions, and original decision evidence.
27. Keep explicit input acquisition usable without a service. Opt-in automatic
    acquisition runs only with the service and available noninteractive access;
    reads, previews, and request admission never trigger acquisition.
28. Apply a management edit after a pending manual edit and disclose the entire
    loaded-to-candidate change. Detect stale positional edits using a revision
    precondition without a confirmation token or persisted execution plan.
29. Discover retained secret references after declaration removal, reset, or
    interrupted provisioning without revealing their values. Unknown reference
    safety remains a cleanup blocker rather than permission to delete.
30. Reject local overload before upstream dispatch, bound buffering for slow
    clients, and distinguish local capacity from upstream throttling. Connection
    and credential deadlines must not terminate valid long-running inference.
31. Use one integration/protocol endpoint resolution in both modes; require explicit
    custom protocol bases and reject unsupported operations or unbound resource
    IDs without probing providers or creating a resource directory.
32. Apply explicit global outbound policy consistently in CLI and service work;
    never inherit ambient gateway settings or fall back directly after gateway failure.
33. Converge concurrent starts on one daemon owner, reuse compatible active
    listeners without reloading, and reject incompatible or unidentified owners
    without automatic takeover, restart, or port changes.
34. Coordinate tmax-owned refresh across consumers with a finite deadline and
    guarded publication; cancellation and authorization replacement must not
    allow an old result to overwrite the current authorization or replay inference.
35. List native sessions for each supported Agent target without writing native
    stores, and import one selected visible conversation into another declared
    target as a new native session. Preserve the source, exclude hidden reasoning
    and provider-owned state, require native visibility and readback verification,
    detect repeats, and reject unqualified versions, same-store destinations, or
    unsafe live writes. Do not import structured configuration, credential state,
    or routing state.
36. Exercise session working-directory boundaries: list a null, missing, or
    ambiguous recorded cwd, filter by cwd without matching additional roots, fail
    default import when the source cwd is absent or ambiguous, succeed with an
    explicit existing absolute `--cwd`, report the effective destination cwd, and
    report omitted additional workspace roots. Confirm destination project files,
    instructions, settings, and permissions are not copied, and that a
    cwd/project-filtered native picker is not treated as proof that a session is
    absent.
37. Exercise an unrecognized newer or older native schema and unknown native
    fields: a recognized readable target remains listable within bounds, an
    unqualified writer fails closed, another target remains unaffected, and no
    core rule depends on a fixed table, file, field, or path-encoder name. Confirm
    a legacy schema is not silently treated as current.
38. In the DSH plugin page, present each declared Agent target as a Harness, add
    and remove its model selections without writing actual configuration, and
    apply Harnesses one at a time. Confirm `待应用` follows the
    desired-versus-last-applied target revision, a successful apply makes that
    Harness current, a restored record is unapplied, and applying one Harness
    leaves another Harness's actual configuration and retained snapshot unchanged.

An agent's native mode may remain the only supported path for a particular
subscription. Such a limitation must be named, not described as complete
cross-agent support. Shared qualification belongs to
[Agent and provider integration](../integrations/spec.md); each provider contract
owns its provider-specific acceptance boundary and external evidence.

## Implementation status

The workspace includes shared management, configuration, routing/input,
protected-storage, native-adapter, Web, and gateway implementations. Agent session
listing and one-way native import are implemented in the workspace; runtime
qualification remains scoped to actual versions, Agent configuration scopes, credentials,
operations, and transports.
Local tests or parser checks do not establish provider entitlement or a verified
hosted-provider tool-call conversation. This specification remains a design and
acceptance contract, not a release claim.
