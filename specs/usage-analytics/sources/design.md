# Usage sources design

**Authority**: This document owns the boundaries, invariants, trade-offs, and
prior-art comparison of usage sources. The [spec](spec.md) owns observable
behavior. The [usage analytics design](../design.md) owns the ledger, reading,
report, and privacy boundaries; [integrations](../../integrations/design.md)
owns provider qualification and inference ownership; [configuration
design](../../configuration/spec.md#provider-usage-source-declaration) owns
declaration validation.

## Laws

1. **Evidence, not access.** A usage source supplies a display-only allowance
   reading from a response tmax already received. It cannot define an endpoint,
   authentication method, inference operation, model discovery, quota
   observation, subscription, or routing fact.
2. **Display-only.** A plugin reading never affects quota guard, suspension,
   recovery, eligibility, admission, priority, failure policy, or input
   acquisition. It is not a quota observation even when both describe the same
   upstream balance.
3. **No network I/O, no code.** The first contract reads bounded response
   headers and executes no plugin code. A credential-bearing GET is a separate
   provider operation with its own trust decision, not an extension of this
   contract.
4. **Bounded evidence.** Only declared numeric headers and typed facts enter the
   product. Raw headers, request IDs, bodies, URLs, credentials, prompts, and
   completions never enter storage, logs, or telemetry. Sensitive header names
   are denied by name, not by plugin choice.
5. **Write isolation.** Header extraction is a small in-process read; the
   reading is enqueued through the existing bounded usage writer. A failed
   extraction or write can never fail, delay, retry, or replay a request or an
   upstream response.
6. **Unknown stays unknown.** A missing, malformed, stale, or conflicting value
   produces no reading or a typed gap. It never becomes zero, a guessed total,
   or a fabricated remaining allowance.
7. **Exact identity.** Source identity is the namespaced plugin ID plus exact
   version and contract. A semantic change requires a new version, and readings
   from different versions are never compared or merged.
8. **Read purity.** Listing, inspecting, validating, and reporting read local
   artifacts only. They do not install, enable, observe, or contact a provider.
   There is no explicit refresh in this contract.

## Placement

```mermaid
flowchart TB
    R["Gateway request\nforwarding, terminal outcome"] --> H["Bounded header capture"]
    H --> X["Enabled usage source extractor"]
    X -->|"display-only allowance"| W["Bounded reading write\ndedupe and stale check"]
    W --> L["Allowance reading\nsource_kind: plugin"]
    L --> P["Reports and insights"]
    L -. "never" .-> Q["Quota observation, guard,\nsuspension, eligibility"]
```

The gateway already owns forwarding and terminal facts. At response receipt,
tmax copies only the manifest's declared header names into the terminal
evidence. At terminal write, a small extractor parses those numeric values and
enqueues at most one reading through the existing usage writer. The writer
performs the dedupe/stale comparison against the newest retained row and inserts
atomically. There is no observation head, no publication epoch, and no second
store.

The CLI reads the same usage store directly. It does not start the daemon,
contact a provider, refresh a credential, or mutate routing.

## Why a plugin layer

The current registry hardcodes each integration's quota destination, normalizer,
display projection, and access projection in one closed match. Adding a custom
provider's header balance means adding another arm to each match, and the
`custom` integration is intentionally forbidden from acquiring quota semantics.
That does not scale to the long tail of compatible services, and it forces a
code release for what is usually a small mapping.

A usage source plugin moves only the **interpretation** of bounded evidence out
of the registry:

| Concern | Owner |
| --- | --- |
| Provider selection, credentials, forwarding, bounds | tmax |
| Inference operations, protocols, auth, model directory | Existing provider integration |
| Header extraction and normalization | Usage source plugin |
| Reading, dedupe, reports, retention | Existing usage analytics |
| Quota observation, guard, suspension, routing | Existing model-routing contract |

This preserves the integration boundary's closed-world rule: a custom provider
still has no inference, discovery, or quota operation. It gains only a
narrowly-scoped, explicitly enabled display source over response headers tmax
already received.

## Plugin boundary

### Declarative first

The first contract uses one manifest with fixed numeric header selectors rather
than executable code. The decision follows from tmax's existing boundaries:

- tmax has no embedded JavaScript runtime and does not execute user scripts or
  arbitrary URLs. Adding one would create a large attack surface and version
  burden for a local Rust daemon.
- Response-header evidence is small and regular. An exact decimal or integer,
  a unit, and a window cover the intended custom-provider header shapes,
  including OpenKodo's two credit headers.
- A fixed numeric selector set is auditable, deterministic,
  fixture-testable, and cannot exfiltrate a credential or perform network I/O.
- The plugin boundary, not the execution model, is the product contract. A
  future out-of-process executable runtime can be added behind the same typed
  input/output and the same display-only boundary.

One manifest describes one allowance window. A provider that reports several
windows needs several plugins or a later schema that adds a window array; the
first contract does not invent a capability identity and head key for a case the
motivating provider does not have.

### No credentialed GET in the first contract

A header source is evidence tmax already received. A GET to a usage endpoint is
different: tmax would send the provider's key to a path chosen by a local
manifest. Exact path, same-origin, and no-redirect rules reduce that risk, but
the request remains a new credential-bearing operation on a custom host. The
custom integration contract says a supplied key's permission for one operation
does not authorize every API on that host.

The first contract therefore has no network I/O and no explicit observation
command. If a provider exposes only a usage endpoint, it remains unknown with a
dashboard link until a separate read-only source contract qualifies the
operation. That future contract must define one exact operation, same-origin and
no-redirect enforcement, an explicit preview, and a separate user consent. It
cannot be smuggled in as a manifest field of this contract.

### No routing promotion

There is deliberately no "routing eligible" flag. A user-installed source is not
a provider integration qualification. Allowing it to feed a quota guard or
suspension would let a local manifest change candidate eligibility, contradict
the routing contract's qualified-evidence rule, and make a bad extraction a
routing outage. A provider that needs routing effects keeps using a registered
integration or a manual input.

## Evidence boundary

### Header capture

At response receipt, tmax copies only the manifest's declared headers into the
terminal evidence. The capture has fixed header, value, and total-byte bounds.
Non-enabled responses capture nothing. The forwarded response is unchanged;
capture is a read of the received header map, not a filter or rewrite.

### Header allowlist is not a security boundary by itself

The manifest chooses header names, so the product must deny sensitive classes
independently: authentication, cookies, session IDs, request/correlation IDs,
and trace headers are rejected by name. Values are numeric only; there is no
free-form string selector. A provider that reports an unexpected non-numeric
value gets no reading, not a retained string.

### No plugin token counters

Token usage already has a protocol-owned capture path. A plugin counter
contribution would need per-axis conflict rules, counter provenance, cost
implications, and additional report disclosure. That is a separate problem with
a different evidence source; the first contract stays allowance-only so the
ledger contract does not grow a second owner.

### No observation head

The existing quota observation head exists for routing applicability, recovery,
and suspension. A display-only reading needs none of those: it is a dated fact,
reports sort it, and `provider inspect` shows the newest row. Direct append with
a writer-side dedupe/stale check is simpler and more reliable than publishing a
display-only observation and then projecting a reading from it. `usage clear`
removes the series; the next response starts a new one.

## Trust and failure

| Layer | Boundary |
| --- | --- |
| Manifest | One local TOML file, no network install or update, no executable content, strict schema and bounds, symlinks rejected. |
| Enablement | Explicit provider declaration, exact version, one source per provider, `custom` only. Validation failure leaves inference usable. |
| Runtime | Read-only header capture, numeric selectors, sensitive-header denylist, no credential exposure, no network I/O. |
| Write | Existing bounded writer; dedupe/stale check; dropped and evidence-missing gaps; never on the request's critical path after forwarding. |
| Read | Effect-free local reads; no explicit observation, provider contact, or credential refresh. |
| Upgrade | A semantic change requires a new version; a referenced manifest cannot be replaced; readings from different versions are incomparable. |

An invalid or missing source is a display unavailability, not an inference
failure or a quota denial. A failed extraction never increments a provider
failure counter, suspends a provider, or changes fallback.

## Prior art

The mechanism borrows the plug-in *boundaries* of three agent harnesses while
rejecting their in-process execution model.

| Concern | DSH / Cordis | Pi | OpenCode | tmax choice |
| --- | --- | --- | --- | --- |
| Plugin unit | Cordis plugin module with `apply(ctx)` and config schema | Extension factory over `ExtensionAPI` | `Plugin.define({ id, setup })` | One local declarative TOML manifest |
| Contribution | Services, tools, events, routes, client slots | Tools, commands, providers, event handlers | Domain hooks such as `http.response` and `model.request` | One header extraction rule |
| Config | YAML mount with per-plugin `config` schema | User/project settings plus package manifest | Layered config plus `options` | Provider-scoped exact `plugin` and `version` |
| Lifecycle | PENDING/LOADING/ACTIVE with effect rollback | Load, reload, idempotent shutdown | Setup, dispose, reload | Validate, install, enable; remove; no runtime hook |
| Isolation | In-process trusted code; handler failure often loud | In-process trusted code; handler errors logged | In-process Bun code; no sandbox | Data-only manifest; no code or I/O |
| Versioning | `engines.dsh` and peer dependencies | npm/git pin and host module mapping | Package version and cache rollback | Schema version, plugin version, exact pin |
| Distribution | npm bundles and a marketplace | npm/git packages and a package gallery | npm, local dirs, git | Local manifest only, no network |

Three patterns are retained: a validated manifest is the contract, activation
is explicit and reversible, and evidence processing is a bounded side effect
that cannot change the request. DSH's `token-meter` and Pi's telemetry contract
also confirm the useful separation between metering/projection and the request
path.

## Storage and compatibility

The ledger already stores typed usage rows and allowance readings. The design
adds provenance, not a second store:

| Change | Boundary |
| --- | --- |
| Reading provenance | A plugin reading uses the reserved source identity `plugin:<id>@<version>`; the report derives `source_kind` from the prefix. Existing rows keep their integration source name, so no schema change is needed. |
| Evidence gaps | An extraction or normalization failure increments a separate evidence-missing count in the readings coverage; it is not a write drop. |
| Configuration | The optional provider `usage_source` table is additive to format version 2; an absent table preserves every existing meaning. An older build that does not know the field rejects the document as an unknown field, consistent with the existing additive-field rule. |
| Existing integrations | Their source IDs, contracts, normalizers, quota observations, readings, and routing behavior remain unchanged. The plugin mechanism does not require migrating them. |

## Rejected alternatives

| Alternative | Rejection |
| --- | --- |
| Add a new hardcoded integration for each custom provider | Requires a release per provider, expands the closed registry, and does not serve the long tail. |
| Let `custom` declare quota GETs directly in configuration | Contradicts the rule that `custom` supplies no quota/discovery semantics; creates arbitrary URL execution and untestable normalization in configuration. |
| Include a credentialed usage GET in this contract | Adds a new credential-bearing operation on a custom host and blurs the custom operation boundary; defer to a separate qualified contract. |
| Persist a display-only observation head | Duplicates dated facts, adds epoch and ordering state, and exists only to be projected back into readings. Direct reading append is simpler. |
| Include plugin token counters in this contract | Needs per-axis conflict rules, counter provenance, cost disclosure, and a second ledger owner; separate problem. |
| OpenCode/Pi-style in-process plugin code | No embedded runtime, no sandbox, and the gateway must not be crashable or blockable by a local usage mapping. |
| WASM plugin runtime now | Adds a compiler/toolchain and ABI surface beyond the current need; the declarative extractor covers the motivating headers. |
| Sum per-request credit deltas | Invents a balance from incomplete local observations and double-counts retries/fallbacks. |
| Reuse quota observation and quota guard for plugin sources | Makes a display mapping a routing authority and violates qualified-evidence boundaries. |
| Compare plugin readings with integration readings in insights | Versions, bases, units, and verification differ; a derived claim would mix incomparable evidence. |
| Scrape the provider dashboard | Product contract forbids browser-session scraping and non-machine-readable usage claims. |

## Delivery slices

1. **Header allowance source, end to end.** Manifest schema and validation;
   install/list/inspect/remove; provider declaration; bounded header capture;
   display-only reading; dedupe/stale writer; report provenance; OpenKodo-shaped
   example; tests and docs.
2. **Additional allowance shapes.** More selectors or multiple windows if real
   providers need them; this is a schema version bump, not a second subsystem.
3. **Read-only usage GET, a separate contract.** One exact credential-bearing
   operation, same-origin and no-redirect enforcement, explicit preview and
   consent, separate trust boundary. Not part of this contract.
4. **Executable adapter boundary.** A separate contract for out-of-process
   adapters if real providers outgrow the numeric selector set. It must preserve
   display-only semantics, bounded timeouts, and no credential exposure.

Slice 1 solves the motivating OpenKodo case without a new integration and
without touching routing. Slice 3 is where generic endpoint-only providers
belong; it must not be smuggled into slice 1.

## Implementation status

The [product implementation status](../../product/spec.md#implementation-status)
remains applicable. This document is a design contract, not a release claim.
