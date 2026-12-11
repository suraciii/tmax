# Usage sources and plugins

**Authority**: This document owns usage source plugins, their declaration and
lifecycle, response-header extraction, and the display-only allowance readings
they produce. The [usage analytics
contract](../spec.md#allowance-readings) owns allowance readings, reports,
retention, and insights; the [product billing
contract](../../product/spec.md#billing-quota-and-renewal-information) owns the
boundary between provider-reported evidence, gateway-observed usage, and a bill.
[Provider integrations](../../integrations/spec.md#supported-operations-and-resource-identity)
own inference operations and qualified quota observations; [model
selection](../../model-routing/spec.md#selection-and-continuity) owns quota
evidence and routing effects. [Configuration](../../configuration/spec.md#provider-usage-source-declaration)
owns declaration fields and validation. [CLI](../../cli/usage/spec.md#usage-source-commands)
owns grammar and result data. Shared terms are defined in
[CONTEXT.md](../../../CONTEXT.md).

This is a target contract, not an implementation claim. The [product
implementation status](../../product/spec.md#implementation-status) remains
applicable.

## Scope

A usage source supplies provider-reported allowance evidence that tmax already
received on an inference response. It exists for custom providers whose balance
or allowance is reported in response headers rather than through a registered
provider integration.

A usage source is not a provider integration. It adds no endpoint,
authentication method, protocol, inference operation, model discovery, quota
observation, subscription fact, or routing input. It cannot change request
forwarding, candidate eligibility, admission, quotas, or failure accounting. It
supplies no price or tariff, and it performs no network I/O on its own or through
tmax.

Token usage is not part of this contract. A custom provider whose response body
carries a recognized protocol usage object already contributes to the usage
ledger through the normal capture path; nonstandard token counters and
credential-bearing usage endpoints are separate future contracts.

```mermaid
flowchart LR
    R["Terminal gateway request\nreceived response headers"] --> E["Enabled usage source\nextraction"]
    E -->|"display-only allowance"| W["Bounded reading write\ndedupe and stale check"]
    W --> L["Allowance reading\nsource_kind: plugin"]
    L --> P["Usage report and insights"]
    E -. "never" .-> Q["Quota observation, guard,\nsuspension, eligibility, routing"]
```

## Usage source plugins

### Manifest

A usage source plugin is one local, versioned, declarative TOML manifest at
`~/.tmax/usage-sources/<id>.toml`. The manifest is the whole plugin: it is at
most 64 KiB, contains no code, and tmax reads no other file from it.

```toml
schema = "tmax.usage-source/1"
id = "openkodo-credits"
version = "1.0.0"
title = "OpenKodo credit headers"
description = "Display OpenKodo credit balances from inference response headers."
reference = "https://api.openkodo.ai/docs"
window = "credits"
basis = "credit"
unit = "micro-credit"

[extract]
remaining = { from = "header", name = "x-openkodo-credits-remaining-micros", type = "exact_decimal" }
used = { from = "header", name = "x-openkodo-credits-used-micros", type = "exact_decimal" }
```

| Field | Required meaning |
| --- | --- |
| `schema` | Exactly `tmax.usage-source/1`. |
| `id` | Stable identifier matching `[a-z0-9][a-z0-9-]{0,63}`; the installed file name. |
| `version` | Exact semantic version of the extraction semantics. A semantic change requires a new version. |
| `title`, `description` | Short display strings; no secrets and no executable instructions. |
| `reference` | Optional absolute HTTPS documentation URL; display metadata, never a fetch destination. |
| `window` | Stable nonempty window label. |
| `basis` | `credit`, `remaining_percent`, or `consumed_percent`. |
| `unit` | Required for `credit`: the documented unit of `remaining`, `used`, and `total`. Forbidden for a percentage basis. |
| `status` | `success` or `any`; default `success`. |
| `extract` | Header selector table defined below. |

A plugin id is a local source name, not a provider integration id. Source
identity is the reserved string `plugin:<id>@<version>`. The prefix keeps a
plugin source disjoint from every built-in integration source string; dispatch
must never select a built-in normalizer from a bare source string a manifest
could shadow. The version is part of the source identity, so readings from two
plugin versions are never the same series.

### Extraction

Only `header` selectors are recognized. Each selector names one exact header and
one numeric type; a selector that does not resolve, does not parse, or is
outside its field's range makes the reading fail closed.

| Selector | Type | Rule |
| --- | --- | --- |
| `remaining`, `used`, `total` | `exact_decimal` | Nonnegative base-ten value without a sign, exponent, NaN, or infinity; at most 64 bytes. |
| `percent` | `exact_decimal` | Inclusive range 0 through 100. |

A `credit` basis requires `remaining` or `used`, forbids `percent`, and requires
the manifest `unit`. A percentage basis requires `percent`, forbids the counter
fields, and forbids `unit`. When `total` and another counter are present,
`total > 0`, `remaining <= total`, and `used <= total`. A missing counter is
never inferred by subtraction.

A header selector must use a lower-case HTTP header name. These names, and any
name containing `secret` or `password`, are rejected:

```text
authorization, proxy-authorization, cookie, set-cookie,
www-authenticate, proxy-authenticate, x-api-key, api-key,
x-auth-token, x-session-id, x-request-id, request-id,
x-correlation-id, traceparent, tracestate
```

Extraction retains no header name, raw value, request ID, or text. Only the
typed value is retained. An allowed header that does not match the field's
numeric type makes the reading fail closed; it is never retained as a string.

### Manifest bounds

The manifest is at most 64 KiB and declares at most 16 selectors and at most 8
headers. A captured header value is at most 1024 bytes; a capture with more than
8 declared headers or 8192 header bytes fails closed. Unrecognized, oversized,
or malformed evidence is not retained.

## Declaration and lifecycle

### Installation

`usage source add PATH` validates one manifest file, copies it to
`~/.tmax/usage-sources/<id>.toml`, and reports the installed `id` and `version`.
The source path must be a regular file, not a symlink; the installed file must
not be a symlink either, and the installed `usage-sources` directory must be a
real directory rather than a symlink. A dry run validates without installing.

An existing `id` is not overwritten unless the operation explicitly replaces an
unreferenced install. A different version is a replacement request and is
refused while a provider references the installed version. A replacement reports
the previous and installed versions.

`usage source remove ID` removes only an unreferenced installed file. A
referenced plugin is a blocked operation with the referencing providers named.
tmax never downloads, updates, or resolves a plugin from the network. A manually
placed file is visible but not trusted until validation succeeds. Editing an
installed manifest in place is unsupported; `usage source add` is the only
supported update path.

### Provider declaration

At most one usage source plugin is enabled per provider. The declaration is
optional and belongs to the provider:

```toml
[providers.openkodo.usage_source]
plugin = "openkodo-credits"
version = "1.0.0"
```

Only a provider with the `custom` integration may declare a usage source
plugin. A known integration's qualified sources remain authoritative; adding a
plugin to a known integration is invalid. The declaration adds no inference
operation and cannot change the provider's endpoints, authentication, protocols,
models, or conversions.

A provider update that sets the declaration requires an installed, valid
manifest with the exact version. If the manifest later disappears or becomes
invalid, the provider configuration remains structurally valid and inference
continues; the source becomes unavailable with a typed reason. Clearing the
declaration stops future readings and leaves retained readings untouched.
Removing a provider removes its declaration and does not remove the installed
manifest. `usage clear` removes plugin readings under the parent clear contract;
it does not remove a declaration or a manifest and never changes an upstream
allowance.

## Readings

### Extraction and write

When a terminal request's response matches the declared `status`, tmax reads only
the manifest's declared headers from the already received response, extracts the
typed values, and enqueues at most one display-only allowance reading through the
existing bounded usage writer. Extraction is a small, in-process header read; it
does not buffer, retain, or reinterpret the response body and never delays
forwarding.

The reading carries:

| Field | Required meaning |
| --- | --- |
| Provider binding | Provider incarnation and authorization generation the response belonged to. |
| Source | `source = "plugin:<id>@<version>"`; the report derives `source_kind = "plugin"`. |
| Window | The manifest's window label. |
| Observation time | When the response headers were received. |
| Received time | When tmax wrote the reading. |
| Values | The basis, exact percentage or counters, unit, access state `unknown`, no reset, and freshness `unqualified`. |

The reading is display evidence only:

- It is not a quota observation and no quota operation, quota guard,
  suspension, recovery check, eligibility rule, admission decision, priority
  rule, failure counter, or input acquisition reads it.
- It cannot establish a subscription or claim that an upstream allowance is
  currently available.
- It is not counted as a gateway request, token usage, or cost.
- It never participates in a cross-source insight comparison.

### Dedupe and order

One provider binding, source, and window has one reading series. Before a row is
inserted, the writer compares it with the newest
retained reading for that series:

```text
if newest exists and candidate.observed_at < newest.observed_at  -> skip stale
if newest exists and candidate basis/values/unit/access
   equal newest                                                     -> skip unchanged
otherwise                                                        -> insert
```

A skipped stale or unchanged candidate creates no row. An extraction failure
(absent, malformed, oversized, or out-of-range declared evidence) creates no row
and increments a separate evidence-missing count; a failed write increments the
reading dropped count. The two gaps are never merged.

`usage clear` removes the series rows; the next qualifying response starts a new
series. There is no observation head, current value, or publication epoch to
reconcile.

### Reports and insights

A published plugin reading appears in the normal allowance section of a usage
report with `source_kind = "plugin"` and its source identity. A report discloses
that plugin sources are local, user-installed, display-only evidence and are not
provider integration observations. Reports never add plugin readings to token
totals, cost estimates, or request counts, and never subtract them from observed
usage to present a combined remaining allowance.

`quota_pace` refuses with `unverified_source` when an evaluated reading comes
from a usage source. A plugin reading is never compared with an integration
reading or used to derive a pace claim.

## Failure and coverage

| Condition | Result |
| --- | --- |
| Plugin not installed, invalid, or version-mismatched | Source state `unavailable` with a typed reason; inference unaffected. |
| No enabled source for the provider | No reading; not an error. |
| Missing, malformed, oversized, or out-of-range declared evidence | No reading; evidence-missing count increments; request outcome unchanged. |
| Write queue full or write failed | Reading dropped; no request effect. |
| Request retried or fallen back | Only the terminal request's final response contributes; earlier attempts contribute nothing. |
| Concurrent responses | The writer keeps the newest observed reading and drops a stale candidate; an unchanged candidate is not duplicated. |

A missing reading is not a provider quota denial, an upstream failure, a
failure-policy event, or a reason to suspend a provider. It is missing local
display evidence.

## CLI and Web inspection

The CLI exposes plugin management, provider declaration, and the same report
facts as the parent usage contract. The Web exposes the same report facts
read-only and the provider's usage-source state; it does not install, enable, or
observe a plugin in this contract.

| Operation | Boundary |
| --- | --- |
| `usage source list` | Installed plugins, validation state, and referencing providers; bounded. |
| `usage source inspect ID` | Manifest summary, window, basis, unit, validation state, and references. |
| `usage source validate PATH` | Schema, bounds, selector, and numeric validation without installing; invalid output names the failing field. |
| `usage source add PATH [--dry-run] [--replace]` | Installation or validation only; no provider is enabled implicitly. |
| `usage source remove ID` | Unreferenced removal only; blocked removal names references. |
| `provider update PROVIDER --set usage_source.plugin ID --set usage_source.version VERSION` | Provider declaration under the provider edit contract. |
| `provider update PROVIDER --clear usage_source` | Stops future readings; retained readings remain. |
| `provider inspect PROVIDER` | `usage_source` state, plugin, version, last reading, and a typed reason when unavailable. |

A provider's saved and loaded declarations may differ. `provider inspect` reports
the loaded view when an identified daemon is available and the saved view
otherwise, and labels which view it used. A missing source never blocks
inference.

## Privacy and trust

- A plugin manifest is a local artifact under `~/.tmax/usage-sources`, restricted
  to the current operating-system user.
- No manifest, evidence, reading, or report is uploaded, synced, published,
  included in logs, or sent through telemetry.
- Only allowlisted numeric header values and typed facts are retained. Raw
  headers, request IDs, response bodies, request URLs, credentials, prompts,
  completions, and upstream account identity are never retained.
- A plugin has no network I/O and receives no credential.
- The initial contract executes no plugin code. A later executable or
  credential-bearing contract requires an explicit trust decision and a process
  boundary; it cannot silently upgrade this one.

## Observable acceptance

1. An enabled header source produces one display-only allowance reading from a
   qualifying terminal response, with exact values, unit, window, source kind,
   namespaced source identity, and without retaining raw headers or
   request IDs.
2. An unchanged or stale extraction appends no duplicate reading; a changed
   newer value set appends one reading.
3. A missing, malformed, oversized, or out-of-range header, an invalid manifest,
   a missing plugin, or a full write queue leaves the request outcome and
   forwarded response unchanged and produces no fabricated value.
4. Plugin readings never appear in quota inspection, quota guard, suspension,
   recovery, eligibility, admission, priority, failure counters, or input heads.
5. `usage summary` and `usage breakdown` report plugin readings separately from
   tokens, cost, and requests, and the disclosure identifies them as display-only
   local evidence.
6. `usage source validate` rejects a manifest outside the declared schema,
   bounds, basis/selector consistency, sensitive header, or numeric invariant
   with a typed field error, without installing it.
7. `usage source remove` refuses a referenced plugin and names the references;
   clearing the declaration then permits removal.
8. Existing provider integrations, quota observations, allowances, reports, and
   routing behave unchanged when no usage source is declared.
9. A plugin source always resolves to the reserved `plugin:` namespace; a
   manifest ID that resembles a built-in source cannot reach a built-in
   normalizer, quota display, denial, or suspension path.
10. A plugin cannot make tmax perform network I/O, execute code, or read a
    credential or local file.

## Non-goals

- Token counters, credential-bearing GETs, provider endpoints,
  executable/scripted/WASM plugins, or background polling.
- Provider authentication, inference operations, model discovery, subscription
  facts, or billing facts.
- Routing, eligibility, quota guard, suspension, admission, priority, failure
  policy, or input acquisition effects.
- Per-request credit deltas, credit-to-token conversion, or credit totals.
- Dashboard scraping, browser sessions, or natural-language extraction.
- Per-session, per-project, per-turn, or direct-traffic usage.
