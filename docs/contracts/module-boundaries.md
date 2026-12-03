# Module Boundaries

## Scope

This contract defines the typed module boundaries, dependency direction, and
inter-module communication rules for Deve Sub.

### 2FA generation boundary (M2)

`TotpSecretRepository::upsert` admits setup only while 2FA is disabled.
`enable_if_current`, `disable_if_current` and
`replace_recovery_codes_if_current` compare the existing ciphertext and nonce
to the generation verified by Application. SQLite owns the flag, secret and
recovery-code transaction, including rollback on any failed statement. Recovery
codes must belong to that user. Conditional writes acquire admission before
reading other state; stale operations cannot mutate a later enrollment.
Already-enabled enrollment retains the existing 409 response; replacement of
the verified secret retains the invalid-code response. No REST DTO changes.

### Import parsing and outcomes (M3/M4)

Automatic JSON detection uses outbound shape: a `type` field selects sing-box,
including mixed or unknown types; `protocol` without `type` selects Xray.
Empty or unmarked outbound lists retain the existing sing-box fallback.
Supported-node counts do not determine format, so unknown protocols remain
inspectable rather than being accidentally reparsed as another format.
Protocol owns JSON dialect dispatch and node mapping through `parse_auto_json`;
Application retains the byte/UTF-8 guards and input-family heuristics. Dispatch
reuses one completely parsed document. JSON syntax errors precede container
checks, and the raw entry limit applies before ShadowTLS wrapper absorption.

`ImportNodesResponse.outcomes` contains every extracted entry in input order,
including parser failures and storage outcomes. Blank/comment-only URI lines
are omitted. Container formats report extracted nodes. `failed` and the Failed
entries agree; duplicate/reactivated results retain their repository identity.
Raw failed input is returned only in the authorized management response; parser
diagnostics written to tracing do not include source or credential text.

### Subscription integer bounds (M6)

Subscription traffic limits are either null (unlimited) or 1 through
9223372036854775807 bytes, inclusive. Template version pins must also fit the
nonnegative signed 64-bit storage range. Create/update validate these bounds
before persistence and return 400 on invalid input; adapter conversions must
reject overflow rather than wrap values into negative SQLite integers.

### Audit lifecycle boundary (M10)

`AuditLogRepository` owns bounded candidate selection and atomic delete plus
receipt; application audit commands own retention validation and receipt
construction. Delivery never performs SQL. `GET /api/v1/audit-logs/policy`
reports effective retention days (0 disables automatic expiry) and batch size.
`POST /api/v1/audit-logs/cleanup/preview` accepts `keep_days` (1–3650), returns
`before_unix_ms`, ordered `entry_ids` (at most 500), and `has_more`.
`POST /api/v1/audit-logs/cleanup` accepts that cutoff and exact ID list, returns
`deleted` and `receipt_id`. Invalid scope is 400; changed candidates are 409;
timeout is 503. All three routes require an administrator and mutations use
same-origin CSRF protection. Cleanup scope is independent of viewer filters.
List time filters are inclusive `since` and exclusive `before`, RFC3339 timestamps
at whole-second precision. Configuration is server-owned and read-only in Web.

### Template input and history boundary (M5)

`spec_yaml` on template create/update accepts the original V3 document or
Clash/Mihomo routing YAML (`rules`, `proxy-groups`, `rule-providers`, `dns`,
`tun`), including a bare YAML rule list. `mode` may only be `rule`; `proxies`
may only be null or an empty list and is filled from the selected compatible
pool. Whole group-member tokens `__PROXY_NODES__` and `__PROXY_PROVIDERS__`
expand respectively to sorted eligible node names and an empty provider set.
The latter and `include-all-providers: true` produce normalization warnings,
including cache hits; actual `proxy-providers` and group `use` are rejected.
Filtering, deduplication, selection scope and empty-group blocking still apply.
Tokens are reserved group names, and token-named pool nodes receive output
aliases. No interpolation occurs inside DNS/rules/URLs. Original text is preserved. Native
templates generate for `mihomo` only. No UI parsing or client conversion is
permitted. The optional internal `TemplateSpec.clash` stores validated native
sections as YAML text with mapping order preserved; absent means existing V3 behavior.
YAML diagnostics expose static categories and locations without authored values.
Literal NEL/LS/PS characters are rejected even in comments; double-quoted
Unicode escapes remain supported. The M5 plan records the migration grammar
boundaries and remediation for historical stored YAML.
Compact question-mark flow syntax is rejected when parser versions disagree on
its meaning; explicit entries need a separating space and literal text can be
quoted. The M5 blueprint records the narrow grammar compatibility limits.

`TemplateRepository::update_with_version` allocates and returns the committed
history number atomically; it must exceed every existing version, including
after rollback. `GET /templates/{id}/versions/active` returns the active
version. History accepts an exclusive `before_version` cursor and returns
`next_before_version`; an absent cursor retains the first-page behavior.
Each page is bounded to 100 versions. Native validation errors return 400;
generation errors never replace the last successful output. Deleting a referenced
template returns 409 `template_in_use`. Pinned subscription cache fallback must
match both the requested version and generation mode.
`GenerationCacheRepository::store` atomically protects the newest matching
lenient result for each persisted subscription's selection/version pin, plus
the active result, while keeping at most eight additional inactive entries per
template/profile. Subscription edits/deletion release old protection on the
next store. Storage owns this retention transaction; no new delivery operation
or cross-repository application transaction is introduced.

The SQLite cache adapter requires the existing master key and persists generated
content only in a v2 envelope bound to the row ID/cache key. Decryption failure
is a storage error, never a plaintext fallback. Schema 0029's explicit keyed
backfill preserves cache identity and retention/fallback references; pending
legacy payloads prevent serving or backup. Restore authenticates the staged
cache before publication. See [storage migration policy](../plan/13-storage.md#encrypted-generation-cache-0029)
for key requirements, rollback and historical plaintext limits.

The resolved selector bounds all group membership, including explicit and quick
groups, for both admin generation and delivery. Explicit out-of-selection nodes
are reported as `outside_selection`. Empty resolved Mihomo groups and unsupported
Mihomo group types fail before publication in both generation modes.
Unsupported groups return 422 `incompatible_groups` from generate/preview, with
the group names and types in the error message. Cache keys
include a generation semantics version; old active/fallback entries whose keys
do not match current semantics are unavailable until valid regeneration.

### Template and subscription listing (M5/M6)

Both lists use ascending IDs and an exclusive cursor. The API returns the
current page's last ID as continuation only when the same SQLite read finds
another row. The subscription read applies the current owner to the entire
selection. The repos decode only the rows returned for the requested page.

### Short-code replacement boundary (M6)

`ShortCodeRepository::replace` receives the new credential and replaces its
subscription's current short code atomically. It never trusts an old ID read by
the caller. Concurrent replacements preserve exactly one current credential;
failed writes preserve the previous credential and reference.

### Node list pagination (M4)

The API reads up to 10,000 nodes in ascending ID order after the exclusive
cursor. It returns the last ID of the current page as continuation only
when the same read finds another matching node. The adapter decodes and
decrypts only the returned entries.

### Source refresh cancellation boundary (M4)

Manual and scheduled refreshes share the application cancellation registry.
The runner owns each registration until completion or drop. The cancel endpoint
returns 200 with `cancelled=true` when it signals the worker; clients continue
polling for its final outcome. Terminal jobs return `cancelled=false`. A live
job without a registered signal returns 503 `cancel_unavailable`, leaving the
job and source lease intact. Only the runner records cancellation after observing
it before publication; a refresh past that boundary completes normally.

The source scheduler observes shutdown within a tick, stops new admission and
drains already admitted workers. A lease acquisition that overlaps shutdown
finishes its durable transition and cancels before fetch. The CLI's bounded
grace/abort fallback still applies to workers that cannot finish normally.

### Probe history boundary (M7)

Cancelling an active run drops in-flight probe work and skips queued probes.
Both have `skipped=true` with no RTT or network error recorded. Measurements
already returned by the adapter remain eligible for latency history.

Probe results mark nodes absent at initial lookup as `skipped=true` with no RTT
or fabricated network error. `LatencyRecordRepository::batch_create` atomically
stores measurements for nodes still present at the write boundary, omitting
deleted nodes without losing other records. Measurements of subsequently
deleted nodes remain diagnostic run results. Other storage failures propagate:
the runner records Failed with collected results unless another terminal state
has already committed. Completed means eligible latency history was persisted.

### Independent source provenance (M4)

`NodePoolRepository::import_nodes` records independent provenance for inserts,
active duplicates and reactivations in its write transaction. Remote reconcile
cannot withdraw that contribution or replace manual overrides/tags. The storage
adapter uses the existing persisted node label for independent provenance and
live bindings for remote labels.

### Source listing boundary (M4)

`SourceRepository::list_page` reads sources in ascending ID order after the
exclusive cursor. Page size is bounded to 1–100. A continuation contains the
last returned ID only when the same read finds a later row. The adapter decodes
and decrypts only sources in the requested page.

### Source cache invalidation (M4/M5)

`UpdateSourceRequest.url` is optional: omission/null retains the current secret,
while a nonempty string explicitly replaces it; an empty string returns 400.
Response URLs remain masked. `SourceRepository::update_config` atomically
applies a `SourceConfigUpdate`, preserving an omitted URL's ciphertext, HTTP
method and headers from the current row. It returns the updated source and
commits its pool-revision invalidation together; concurrent URL replacement
cannot be reverted by an unrelated edit that omitted the URL.

Both configuration update paths obtain write admission before checking for a
Running refresh. A live lease rejects the edit with `RefreshInProgress` (HTTP
409 `refresh_in_progress`). Successful edits clear the active snapshot ETag
inside the source transaction; cached raw response validators must not bypass
new parsing/filtering settings. Last-good snapshot contents remain available.

`ReconcileInput.job_id` is required for application refreshes. Reconcile validates
the Running lease's source ownership and commits Completed with all published
data; a lost lease or terminal-write failure rolls the transaction back. Direct
repository reconciliation fixtures may omit the job. The 304 touch operation
requires its job ID and atomically commits fetched_at plus Completed. Terminal
failure/cancellation handling must never relabel a committed refresh. Failure-policy
disabling also checks the matching Running lease inside its update statement;
a late reclaimed failure has no authority over newly edited configuration.

`SourceRepository::update` and `delete` commit their pool-revision invalidation
atomically with the source mutation. Prior
generation semantics are not trusted as direct hits or last-good fallback.

Source deletion also withdraws orphaned remote-only nodes and advances the
pool-meta cache floor in this transaction. The generation-cache repository
enforces that floor on all reads, stores and activation; a rejected stale store
or activation cannot disturb a newer valid result. This boundary survives
restarts and overrides last-good fallback after explicit source withdrawal.

## Hexagonal layering

```text
Delivery → Application → Domain → Ports ← Adapters
```

Dependencies point inward only. No outer layer may be referenced by an inner
layer.

## Layer responsibilities

### Delivery (apps/server, apps/cli, apps/web)

- HTTP handlers (Axum), CLI commands (Clap), web UI (Dioxus/React), public
  subscription endpoints.
- Dispatches typed requests to application commands/queries.
- Contains no business rules. No cross-repository hand-stitched transactions.

The Delivery layer exposes two distinct HTTP surfaces in `apps/server`:

- **REST admin surface** (`/api/v1/*`): cookie-authenticated, `AdminUser`
  guarded, returns JSON DTOs. Handlers map to application commands/queries.
  Documented in the OpenAPI spec.
- **Public subscription delivery surface** (`/sub/{token}[/{profile}]`,
  `/s/{code}`): path-token authenticated (no cookie), returns generated
  subscription content with profile-specific `Content-Type` and delivery
  headers (`ETag`, `Last-Modified`, `subscription-userinfo`,
  `Cache-Control: private, no-cache`). The delivery handler is a thin adapter:
  it resolves the token, delegates enforcement and generation to Application
  commands, and contains no business rules or cross-repository transactions.
  Not bound to OpenAPI security schemes (uses path tokens, not cookie auth).

DTOs and `ToSchema` derives for both surfaces live in `deve-sub-contract`
per ADR-0004. Path, method, and status definitions live in `apps/server`.

### Application (crates/application)

- Commands (mutate state), queries (read state), jobs, event handlers.
- Orchestrates domain services and ports.
- Does not execute SQL directly. Calls port interfaces.

### Domain (crates/domain)

- Canonical node model, aggregate invariants, domain events.
- Defines port traits. No I/O, no framework types, no database access.
- Depends only on `deve-sub-kernel`.

### Ports (defined in domain/application)

- Interfaces for storage, HTTP fetching, GeoIP, probe, file I/O, release
  update, notification.
- Adapters implement these interfaces.

### Adapters (crates/storage-sqlite, crates/adapters, etc.)

- Implement port traits.
- Contain SQL, HTTP clients, file system access, external service bindings.
- No business rules. No domain logic.

## Inter-module communication

- Modules communicate via public Service, Command, Query, or Domain Event.
- No module reaches into another module's internals.
- No circular dependencies.
- Cross-module calls must appear in this contract or a named more-specific
  contract.

## Forbidden patterns

- API handler that crosses multiple repositories in a hand-stitched transaction
  (constraint #6).
- UI component that parses nodes, generates subscriptions, or judges
  compatibility (constraint #4).
- UI direct database access (constraint #5).
- Generic "universal repository" without business meaning.
- Per-table service without business meaning.
- Full event sourcing (use state tables, audit logs, outbox instead).

## Crate dependency graph

```text
apps/server, apps/cli, apps/web
    ↓
deve-sub-application
    ↓
deve-sub-domain
    ↓
deve-sub-kernel

deve-sub-contract ← shared across delivery and application
deve-sub-protocol, deve-sub-emitter → deve-sub-domain
deve-sub-storage-sqlite, deve-sub-adapters → port traits in domain/application
```

## Authority

- Architecture: `docs/plan/03-architecture.md`
- Workspace layout: `docs/plan/04-workspace-layout.md`
- API boundary: ADR-0001, ADR-0004

### Production dependency checks

The architecture gate classifies every workspace package. Normal,
target-specific and build dependencies obey the same boundary; dev-only
integration-test dependencies may use real adapters. New packages require an
explicit classification. The permitted local dependencies are:

| Package family (`deve-sub-*`) | Permitted production dependencies |
|---|---|
| kernel, contract, yaml | No other workspace package |
| ci tooling | yaml |
| domain, security, observability | kernel |
| protocol, emitter | kernel, domain, yaml |
| compatibility | kernel, domain |
| application | kernel, contract, domain, security, protocol, emitter, compatibility, yaml |
| storage-sqlite, inmemory, adapters | kernel, domain, application, security |
| server | kernel, contract, domain, application, security, compatibility, web |
| web | contract |
| cli | All production packages; never CI tooling |

Domain/value/codec/application packages cannot depend on SQLx, Axum, Reqwest or
Dioxus. Kernel, contract and domain also exclude Tokio. Web cannot depend on
server I/O frameworks; server cannot depend on SQLx or Reqwest. Library errors
remain structured with `thiserror`; `anyhow` is confined to CLI composition
and repository tool entry points. These are dependency checks, not proof that
every function respects its layer; source review remains necessary.

Verification: `python3 scripts/check_architecture.py` checks all tracked and
untracked Rust source, including tooling; `python3 scripts/tests/test_architecture.py`
injects forbidden edges, target/build bypasses and valid integration-test edges.

## HTTP state capabilities

The root server state is a composition container. Route extractors use
`FromRef<AppState>` projections for authentication, users, sources, nodes,
templates, subscriptions, public delivery, probes, dashboards, audit and
health. Each projection exposes only the Ports/services used by that route
family; it cannot be converted back into root state. Authentication guards
use the auth projection. Registration/wiring may mention root state; route
handlers may not extract it. Multi-repository business transactions remain
Application commands backed by atomic storage operations.

Production `apps/server` must not depend on concrete SQLite or general adapter
crates; integration tests may use dev-dependencies. CLI remains the sole
production composition root. Contract DTOs are shared with Web using serde;
OpenAPI derives are enabled by the `openapi` feature only in API delivery.

### Probe traffic commit boundary

`ProbeSourceRepository::commit_sync` owns one transaction: compare the source
revision, persist its new counter/status, insert the traffic delta batch and
its lifetime/daily projections. Delivery dispatches `sync_probe_traffic` and
cannot assemble this transaction. Revision conflict maps to HTTP 409.

### Authentication and credential response boundary

Login and 2FA use the canonical transport peer IP unless explicitly configured
to trust validated proxy headers. Saturated password verification returns 429.
All /api/v1 responses and HTML are no-store; responses also set nosniff,
X-Frame-Options: DENY, frame-ancestors 'none', and no-referrer. Public delivery
keeps private/no-cache and ETag support. Subscription short-code probe counters
are separate from login counters; malformed secret paths are redacted before
tracing. Exact operational limits belong to the M2 and M6 blueprints.

### Node organization boundary

`POST /nodes/import` rejects whitespace-only content with 400 `invalid_input`
before parsing or persistence, independent of the selected input format.
Successful imports retain the existing new/duplicate/failed count response.

`GET /tags` returns the complete user-authored tag catalog, including tags with
no node assignments. Web categories render this catalog independently of node
pagination; their counts describe loaded node membership, not server totals.
`GET /nodes/{id}/override` returns the complete editable override state.
`PATCH /tags/{id}` replaces the tag's name/color while retaining its identity.
`POST /nodes/batch-tags` accepts `mode: replace | add | remove` (default replace).
Mutation modes are evaluated against current stored memberships atomically;
Delivery never reads and rewrites sets to emulate add/remove. Domain graph
validation uses the same protected snapshot as chain persistence. Invalid or
missing references leave the whole batch unchanged.

### Historical node security recovery (0030)

`NodeSecurityPlan` is the explicit reviewed mapping boundary for original node
identities. `SqliteNodePoolRepository::security_snapshot` returns persisted base
fields before overrides. `apply_security_plan` atomically checks original key
binding, pool revision and each old ID/revision/fingerprint, preserves references
and user settings, records the batch and changes distribution eligibility plus
the global withdrawal floor. Node identity fingerprints retain the existing
43-character base64url HMAC format; map/artifact SHA256 and key fingerprints
are 64-character hexadecimal strings. No display-name/endpoint inference or
ordinary reimport is permitted. RestoreTLS requires the same old ID to already
be quarantined; it authenticates base identity, changes only TLS ciphertext and
identity revision/fingerprint, rejects collisions and verifies stored results.
A verified replay authenticates repaired TLS against the prepared policy and
recorded identity; quarantine replay proves unchanged recorded metadata only
and cannot release the node.

`migrate --security-map PATH --preview` parses exact hashed artifacts through
the backend, verifies the same staged transaction as application, prints the
exact blocked/chain-dependent IDs and global cache impact, then discards staging.
Actual mapping application retains the original DB/key rollback pair before
publishing staging. A populated schema prefix before 0030 needs an explicit
review result, including empty actions if no affected ID was confirmed. Restore
refuses to implicitly upgrade historical node snapshots without that review.
Non-prefix or conflicting historical migration ledgers remain rejected.

`NodePoolEntry.security_quarantined` and REST `NodeDto.security_quarantined`
include transitive chain dependency. They are independent of override enabled
state. Generation, compatibility and final emission use this eligibility.
Required in-scope fixed/explicit references fail clearly in either generation
mode; out-of-selector references cannot make an unrelated selection fail.
Automatic groups retain eligible nodes. Native explicit required references
observe the same rule; ordinary source-withdrawn group branches retain their
existing REJECT behavior. Web renders server-projected state only. See
[recovery plan](../plan/15-historical-node-security-recovery.md).
