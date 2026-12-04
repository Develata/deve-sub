# Acceptance Gates

## Scope

This document defines the PR-gate command set and evidence-state rules for
Deve Sub. Every PR or commit must run the applicable gates and report real
output or honest not-run state.

## Evidence states

- **pass**: the gate ran and produced successful output.
- **fail**: the gate ran and produced failing output.
- **planned**: the acceptance case is registered but not yet implemented.
  `planned` is not `pass`.
- **not-run**: the gate was not executed for this slice. Report honestly why.
- **blocked**: the gate cannot run due to an external dependency. Report the
  blocker.

Only `pass` counts toward completion. `planned`, `not-run`, and `blocked` are
non-pass states.

The [subscription protocol and DNS acceptance matrix](subscription-protocols.md)
separates generated-output coverage from actual client validation. Its approved
follow-up covers structural template expansion, 55 generated/22 rejected matrix
cells, and current pinned-core checks after resolving the earlier four blockers.

## Rust gates

```bash
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo clippy --locked -p deve-sub-web --target wasm32-unknown-unknown --features frontend --bin deve-sub-web -- -D warnings
cargo test --locked --all-targets --all-features
cargo test --locked --all-features --doc
```

## Docs gates

- Mermaid syntax: diagrams in `docs/data-model/` are manually reviewed until
  a validator is wired (deferred — no automated gate yet).
- `matrix.yaml` schema: `tests/acceptance/matrix.yaml` must parse as valid
  YAML with the required fields per case.
- `matrix.tsv` consistency: `docs/acceptance/matrix.tsv` must have the same
  case IDs as `matrix.yaml`.
- Coverage-matrix tokens: `docs/coverage-matrix.md` tokens must match
  `matrix.tsv` IDs.

## Acceptance gates

Acceptance cases are registered in `tests/acceptance/matrix.yaml` and
summarized in `docs/acceptance/matrix.tsv`. Each P0 feature must map to at
least one acceptance case ID (constraint #14).

Not all acceptance cases are executable in every milestone. Report the
applicable subset per slice and record the rest as `planned`.

## OpenAPI gate (when API crate exists)

```bash
# Export OpenAPI spec from code
cargo run --locked -p deve-sub-cli -- openapi > docs/openapi/openapi.json
# Verify the spec is up to date
git diff --exit-code docs/openapi/openapi.json
```

Hand-maintaining `docs/openapi/openapi.json` is forbidden (ADR-0004).

## Authority

- Constitution: `docs/plan/00-engineering-constitution.md`
- Work loop: `AGENTS.md`
- Matrix: `tests/acceptance/matrix.yaml`, `docs/acceptance/matrix.tsv`

## Engineering resource and architecture gates

- CI static topology: `plan/14-ci-verification.md`; evidence format:
  `contracts/ci-evidence.md`. Run `python3 -m unittest discover -s scripts/ci/tests`
  and `cargo test --locked -p deve-sub-ci`, then
  `cargo run --locked -p deve-sub-ci -- inventory`. The matrix covers every workspace member
  and must run the exact full Cargo command. GitHub job results feed the final
  gate; artifacts retain separate source/run/content provenance. There is no
  shadow planner or Rust execution receipt protocol.

- `python3 scripts/check_architecture.py`: Cargo boundaries, scoped HTTP state,
  optional OpenAPI dependency, source fuse and immutable Action references.
  Reviewed legacy source-size exceptions live only in
  `scripts/architecture-exceptions.json`; they cannot grow silently.
  `python3 scripts/tests/test_architecture.py` verifies forbidden layer edges,
  target/build dependencies and permitted test-only adapters.
- Native installer regression: `python3 scripts/tests/test_install.py --binary
  target/debug/deve-sub --web-dir apps/web/dist` requires bubblewrap and built
  assets. It isolates filesystem/PID state, uses real CLI/database/Web paths
  and simulates systemd/account management; it is not DEPLOY-002 VM evidence.
- `python3 scripts/tests/test_docker_health.py --image TAG --platform linux/amd64`
  (or `linux/arm64`) verifies an already built image's architecture, unchanged
  internal healthcheck, <=60s healthy transition, live/ready/Web HTTP and UID
  1000. Each run removes its own labeled container and uses tmpfs rather than
  persistent data. The regular Docker job and both multiarch images use this
  same smoke; a local image from an earlier revision proves only the smoke
  tool, not the current source build.
- `python3 scripts/tests/test_docker_health_deadline.py` checks the HTTP probe's
  total deadline against a real continuously streaming loopback response and
  verifies that normal responses and signal-handler restoration still work.
- `cargo deny --locked check`: advisory, license and registry policy. Exact
  advisory exceptions and their rationale live in `deny.toml`.
- `python3 scripts/install-validators.py /tmp/deve-sub-validators`: checksum-
  verified compatibility tools; run the existing ignored validator tests with
  that directory on PATH.
- `python3 scripts/perf/soak.py --binary target/release/deve-sub --seconds 1800
  --require-telemetry --output /tmp/deve-sub-soak.json`: real application
  workload and RSS/FD/WAL/task envelopes. CI uses 90 seconds; short runs are
  accelerated regression evidence and do not establish years-long reliability.

## Published-image Compose smoke (DEPLOY-001)

### Published `v0.1.1` release evidence (2026-09-23)

The [`v0.1.1` tag workflow](https://github.com/Develata/deve-sub/actions/runs/35777461173)
completed successfully after full CI, native amd64/arm64 builds, signed asset
assembly and the multi-platform image push. The public
[Release](https://github.com/Develata/deve-sub/releases/tag/v0.1.1) contains
both binaries, the Web archive, checksums, the signed manifest and two SBOMs.
The GHCR `v0.1.1` and `latest` references were independently inspected on
2026-09-23; both resolved to OCI index
`sha256:eb79e8313c55104a2b1d027600632dfaa9a3ee0653072b5e9c0aecbda916e93f`
with Linux amd64 and arm64 manifests. The `latest` observation is a point-in-time
result; it is an opt-in moving alias, not the Compose default.

The published amd64 image passed `test_docker_health.py` in 5.704 seconds;
the published arm64 manifest passed in 6.853 seconds under local QEMU/binfmt.
Each isolated run checked the image's built-in healthcheck, UID 1000, a healthy
container, 200 responses for `/`, `/health/live` and `/health/ready`, and
removed its own container. The arm64 run used its immutable manifest digest
because the local multi-platform tag's default `docker image inspect` selected
the host's amd64 variant. Native ARM hardware was not tested here.

The published `v0.1.1` image also passed
`python3 scripts/tests/test_docker_bootstrap.py --image
ghcr.io/develata/deve-sub:v0.1.1`: environment and Web administrator setup,
login, recreation preserving the existing administrator, and three invalid
credential cases. The tests used isolated Compose projects and removed their
own containers and volumes. The repository Compose default at the time pinned `v0.1.1`;
the immutable `v0.1.1` tag's older Compose file needs an explicit
`DEVE_SUB_IMAGE_TAG=v0.1.1` in `.env`, as used in that release's smoke.

This release proof does not promote UPDATE-001/002 or PERF-001/002 from
`not-run` in the acceptance matrix. The dated `v0.1.0` evidence below remains
historical and does not describe the current registry alias.

On 2026-09-13, the published `ghcr.io/develata/deve-sub:v0.1.0` image passed
on Linux amd64 with Docker Engine 29.7.2 and Compose 5.5.0. Anonymous manifest
inspection and `docker compose pull` used an empty Docker config directory.
The registry index digest was
`sha256:1c0f9d4186307cf323e728a42a2557c630767f00aca5b1bb9f917bbc052bf8c9`;
it contains both amd64 and arm64 manifests. Arm64 execution was not tested here.

The repository Compose input SHA-256 was
`0cabbf7d58b51d22f7c0347ceee32b388f6ea7b7b0ef10b0be0dfdfe458b5365`.
The isolated copy changed only the port mapping to `127.0.0.1:0:8080` and used
a fresh random project name and named volume. Reproduction: pull, run
`up -d --no-build --wait --wait-timeout 60`, execute
`exec -T deve-sub /app/deve-sub health ready`, and request `/` plus the emitted
JS, WASM and CSS under `/assets/`. All returned successfully; Web files were
nonempty. Dioxus links JS from HTML and loads WASM/CSS through the application,
so asset discovery must also inspect the dist asset directory.

After `up -d --no-build --force-recreate --wait --wait-timeout 60`, the new
container was healthy and ready, mounted the same named volume, and retained
the master-key hash and a synthetic persistence marker. The test removed only
its own containers/network/volume afterward. This proves fresh deployment and
same-version recreation; it does not prove a cross-version schema upgrade,
browser interaction or arm64 runtime behavior.

The optional `latest` channel is checked by
`python3 -m unittest discover -s scripts/ci/tests`: the actual promotion shell
step is executed with isolated API/registry doubles for current stable,
prerelease, old release, API failure, missing digest and registry failure.
Compose configuration checks cover the default pinned image, a custom version
and a persisted `.env` selecting `latest`. The existing release index also
passed `imagetools create --dry-run` as a single-source alias, preserving both
architectures. Remote `latest` publication and a pull by that alias are not-run:
the current registry has no such tag, and this environment has no GHCR write
credential. The fixed-version smoke above remains the executed runtime proof.

## Container administrator bootstrap smoke (AUTH-001, DEPLOY-001)

On 2026-09-13, `python3 scripts/tests/test_docker_bootstrap.py --image
deve-sub:bootstrap-smoke-26rb09cv` passed all five scenarios on Linux amd64
with Docker Engine 29.7.2 and Compose 5.5.0. The local validation image used
the published `v0.1.0` runtime/Web above, overlaid with the current
`cargo build --locked -p deve-sub-cli --all-features --bin deve-sub` binary and
`docker-entrypoint.sh`. This exercises the changed CLI and entrypoint in a
real container; it is not a full production-image rebuild or registry release.
CI runs the same script against its freshly built `deve-sub:ci` image.

The script uses the repository Compose file with isolated UUID project names,
ephemeral loopback ports and test-only restart policy `no`. Single-quoted
`.env` credentials containing `$`, and a username beginning with `-`, created
an administrator before HTTP startup. Auth status reported initialized and
login returned 200. Neither bootstrap variable remained in `/proc/1/environ`,
and container logs did not contain the password. Recreating with changed
credentials preserved the original login; the new password/account returned
401. With no configuration, Web setup returned 201 and login returned 200.
Missing username, missing password and a short password each made startup
exit nonzero. Only the script's own containers/network/volumes were removed.

`apps/cli/tests/admin_bootstrap.rs` additionally passed five real subprocess
tests for Argon2id persistence, unchanged disabled users, invalid input leaving
no user, concurrent initialization yielding exactly one user, and non-UTF-8
password errors without secret contents. Manual initialization without
`--if-needed` still rejects a second administrator.

The published `v0.1.0` image does not contain bootstrap support. This evidence
does not establish a new published image, arm64 execution or browser UI
interaction; login/setup were exercised through the real HTTP endpoints.

## Login and subscription credential hardening (AUTH-004/009, SEC-007/009/010, OUT-013)

On 2026-09-13, the final source passed `cargo fmt --all -- --check`,
`cargo check --locked --all-targets --all-features`, Clippy with the same
target/feature selection and `-D warnings`, and the full Rust test command
above: 1004 passed, zero failed, seven ignored. The ignored tests are the
explicit real-process soak and six external client-validator tests; they were
not rerun for this authentication slice. Doc tests passed with zero examples.
The production Web build (`scripts/build-web-release.sh`) and current
all-features CLI build also passed. OpenAPI was regenerated from that binary.

Before implementation, targeted regressions reproduced the missing direct-peer
IP limit, missing no-store policy and malformed-path credential logging.
The final tests cover rotating usernames with forged forwarding headers,
canonical proxy/peer fallback, saturated Argon2 work and cancellation retaining
its permit, isolated short-code probe limits, sensitive response headers and
path redaction. Delivery tests prove new 22-character short codes work and
existing eight-character codes remain valid. Existing ETag and token-grace
tests still pass. Read-only review findings were resolved and verified.

Browser plugin not available; the existing Playwright 1.62.1 workflow used
Chromium 151 with the rebuilt CLI and production WASM, isolated fresh/seeded
databases and desktop/Pixel 5 viewports. Seven selected tests passed using
`--project=real-auth --project=ui-009-mobile --project=ui-authenticated`
and `--grep 'Real browser auth|pending login|UI-009'`. They exercise real login,
wrong-password feedback, reload persistence, repeated Enter suppression and
the mocked 2FA page transition. The desktop/mobile subscription flow checks
missing-code guidance without hiding actions, exact copied short-link delivery,
explicit zero-grace rotation, old-token rejection and continued independent
short-link access. Backend Rust tests cover actual 2FA verification.

A separate 1280x800 Chromium smoke on an ephemeral loopback server verified
page identity, nonblank login/dashboard, no framework overlay, successful login
and HTML no-store. Screenshots were inspected and kept outside tracked files.
There were no JavaScript exceptions or unexpected console warnings/errors;
the sole 401 was the expected initial `/api/v1/auth/me` session probe.
This is local source-build evidence, not a new published image. Docker/arm64,
other browser engines, production HTTPS and long-soak execution were not
repeated for this slice.

## Management functional regression (NODE-001/004/005/006/010/018, SRC-005/013, GEN-003/004, OUT-016)

On 2026-09-13, the new isolated functional matrix passed **28/28**, with four
workers, zero retries, zero skipped tests and zero JavaScript exceptions. The
JSON run identifier was `6a908f3c-9ea9-43c4-ae45-fc3204f2eff4`, duration 60.28
seconds. It used the current all-features debug CLI and production WASM with
Playwright 1.62.1 / Chromium 151, desktop and Pixel 5 viewports. Console reports
contained only the two deliberate HTTP 500 responses in the stale-list tests.
Desktop/mobile tag screenshots were inspected; controls and labels remained
readable, the selected color appeared, and tables stayed inside the page width.

Before fixes, real HTTP/browser checks reproduced duplicate-tag 500 responses,
missing-reference acceptance, invalid names, missing preselection, invalid
subscription defaults and concurrently committed chain cycles. The initial
post-fix API matrix additionally caught SQLite 517 during concurrent import;
acquiring the write transaction before reading dedup identities fixed it.
UI runs exposed missing generated CSS and mobile content expansion. The final
matrix includes page reload, all three batch tag modes, source job interleaving,
request timeout, stale-list failure and cross-template response ordering.

The existing browser suite passed **16/16**, including real authentication,
themes, keyboard access, mobile flows and 10,000-node virtualization. The
lifecycle suite passed **3/3**. Source failure with concurrent admin edits passed
the controlled Notify regression for both current keep_on_fail policies.
The details, commands and transport-double boundaries are in
[functional-matrix.md](functional-matrix.md). Subscription output was fetched;
no real proxy-client import was performed for these management tests.

Final `cargo fmt --all -- --check`, `cargo check --locked --all-targets
--all-features`, Clippy with the same targets/features and `-D warnings`, and
`cargo test --locked --all-targets --all-features` passed: **1005 passed,
zero failed, 7 ignored**. Doc tests passed with zero examples. Docs and
acceptance gates checked 154 cases and 377 proof symbols; architecture checked
15 crates; CI helper tests passed 17/17 and inventory covered all 15 packages.
The full Rust run removed proxy variables only for the test subprocess and
used `TMPDIR=$PWD/tmp/functional-acceptance`: system proxy forwarding of ::1 and
the 3.9 GiB /tmp tmpfs otherwise caused environment failures. The subsequent
complete run passed without skipping those tests. The current CSS regenerated identically with Tailwind
4.3.3 and the pinned npm lockfile; its SHA-256 is
`838bd76d95e857bf1c6e8b2ee1c1c115f124abbd135af579b25f91526f1f928d`.
OpenAPI was exported from the current CLI and includes the new endpoints and
reference-error responses. The final node API regression passed 15/15 after
preserving target-not-found precedence; the six concurrent API cases were
rerun successfully after that correction. `cargo deny --locked check` passed advisory, license, ban and source policies;
`npm audit --prefix apps/web --audit-level=high` reported zero known advisories.
The two read-only review lanes closed all accepted
implementation findings and corrected the OUT-016 proof binding.

These are local source-build results. Existing ignored real-process soak and
external compatibility validators, Docker/arm64 execution, other browser engines,
production HTTPS and registry publication were not repeated for this slice.

## Disposable native VM evidence (DEPLOY-002)

On 2026-09-11, `scripts/tests/native_vm.py` passed in a fresh Debian 13.6 amd64
QEMU/TCG guest, systemd 257.13 as PID 1. Cases: fresh installation, mode 0700 data
and 0600 key under the dedicated service account, actual guest reboot, 0.1.0 to
0.1.1 upgrade with exact Web fixture marker, real ExecStartPre rejection and
automatic rollback, failed rollback retaining backups, explicit manual recovery,
SIGKILL after the pending checkpoint, next-run refusal without further mutation,
and recovery from the retained binary/Web/unit. No host account/service changed.

The 0.1.1 binary is an isolated source snapshot with only workspace version
changed; no test release was published and the embedded verification key was
unchanged. Web inputs are the built dist plus distinct fixture markers. Only
release download transport is replaced by a guest fixture; systemctl, accounts,
filesystems, HTTP readiness/version and reboot are real. This evidence is for
the installer, not publisher authentication or signed self-update. UPDATE-001/002
remain not-run at their VM layer; the Rust integration tests still pass.
The separate isolated regression also proves that a successful start followed
by failed old readiness preserves recovery materials.

To reproduce, use a dedicated disposable Debian guest with SSH user `vmtester`,
passwordless sudo, Python 3 and curl; its installed product/data paths must be
empty. A NoCloud seed with an ephemeral authorized SSH key suffices. Use a
checksum-verified official Debian genericcloud image and a separate qcow2 overlay;
QEMU options `-accel tcg -cpu max -m 1024 -smp 2` work without KVM. Forward a
loopback-only host port to guest port 22, and bound the VM lifetime with `timeout`.
The genericcloud kernel has no 9p support; the test transfers a fixture via SCP.
Do not point this harness at an existing installation.

```sh
python3 scripts/tests/native_vm.py --port 24681 --key /path/to/ephemeral-key \
  --known-hosts /path/to/verified-guest-hosts \
  --binary-a /path/to/real-0.1.0 --binary-b /path/to/isolated-real-0.1.1 \
  --web apps/web/dist --output /tmp/native-vm.json
```

The final tested installer SHA-256 was
`5b52650845dd4b334faf3236035972aca2bf920b80652b2ef31435d9f45169d0`.
The harness records input binary and installer hashes with exact case outcomes.
Keep diagnostic JSON; do not publish VM disks, keys or fixture databases.
Power loss during multi-file replacement is not atomic. The pending checkpoint
requires operator recovery; this test does not establish automatic boot recovery.

## Long soak and control-plane boundaries

The separate `optional-long-soak` workflow runs 1800 seconds on manual dispatch,
with a 75-minute job limit and 90-day JSON retention. The ordinary CI gate retains
90 seconds. Reports include initial/peak/final RSS, FD, WAL and DB, per-cycle and
per-second tail slopes, page/freelist counts, history rows and task/limiter counts.
A failed assertion retains partial numeric evidence and never reports PASS.
Freelist is reusable SQLite capacity, not a leak; there is no automatic VACUUM.

Local measurement on 2026-09-11: 1800.062 seconds, 51,641 cycles, 242,732
requests, zero unexpected failures or error logs, graceful shutdown PASS.
RSS initial/peak/final was 40,996,864 / 65,466,368 / 60,534,784 bytes;
FD 18 / 25 / 21; WAL 1,133,032 / 4,371,352 / 4,371,352 bytes;
DB 512,000 / 75,923,456 / 75,923,456 bytes. Tracked jobs peaked at 1 and
finished at 0; panics/cancellations stayed 0; limiter entries peaked/finished
at 5,165. Final page/freelist counts were 18,539 / 0. RSS tail slope remained
positive at 621.626 bytes/second; FD tail slope was zero. This is one measured
envelope, not proof of zero slow leak or a cross-run trend. The run accumulated
51,641 traffic observations and 5,165 refresh/probe rows each inside retention;
DB growth here does not measure expiry reclamation throughput. Final explicit
closure of the harness's SQLite sampling connections was separately exercised
by a 10-second real-process smoke after this long run had started.

The 2026-09-11 read-only GitHub audit found no main protection, repository
rulesets or release-environment protection rules. Repository code does not fix
these settings. Operator action remains: prohibit main force-push/deletion,
require `acceptance-gate`, protect immutable `v*` tags and configure the intended
release environment. No additional reviewer quota or commit-signing ritual is
required by this round; publisher authentication remains the signed manifest.


## M10 log lifecycle verification (2026-09-13)

Owner: primary agent; storage/concurrency and API/UI review lanes closed without
remaining accepted blockers. Scope: AUDIT-001/003/004/005, LOG-001.

- `cargo check --locked --all-targets --all-features` and Clippy with `-D warnings`: pass.
- Full Rust baseline: 89 suites, **1017 passed, 0 failed, 7 ignored**. The existing
  six external client validators and real long-soak test remain not-run; the
  separate 90-second smoke does not promote those to pass. Doc tests: pass.
- `functional.config.ts`: **36 passed**, four workers, zero retries (8 API cases
  plus 14 browser cases at desktop and mobile). Existing browser suite: **16 passed**;
  lifecycle harness: **3 passed**. New cases use isolated old audit fixtures;
  environment retention 90 overrides configuration 0 in the real serve process.
- Storage proves bounded deletion, concurrent confirmation/writing, rollback on
  receipt failure, cancellation while waiting for the write lock, cutoff boundary,
  disabled retention, index selection and pre-migration backup recovery. CLI
  fault injection proves audit failure cannot disable other historical retention.
- Docker rotation against the existing application smoke image (including its
  declared `/app/data` volume): **45000 records written, 26567322 bytes retained**,
  first surviving record 19030, latest marker preserved, **0 anonymous volumes**.
  Declared image volumes are replaced with tmpfs. Only the uniquely labeled test
  container is removed. The same script is registered in the Docker CI job.
- Real 90-second resource smoke: **8039 requests, 0 request failures, 0 error logs,
  3 checkpoint samples**; status PASS. The smoke process explicitly enables the
  maintenance module's debug events so normal application logging can stay quiet.
- Web/WASM build and regenerated pinned Tailwind CSS: pass. Formatting, architecture,
  docs/acceptance gates: pass. Matrix: **157 cases, 150 pass, 7 not-run**, with
  **396 verified proof symbols**. CI helper tests: **17 passed**.

The first browser attempt exposed a test port allocation race with Linux client
ports and an overly exact implicit-label locator; checked ports below the client
range and a role/name locator resolved them. The first resource smoke retained
only info logs and could not see debug checkpoint events; module-level logging
restored the existing assertion. These were rerun successfully, not skipped.

No production audit data or shared system journal was cleaned. Native systemd
journal retention remains host-owned. This verification does not publish a new
image, change an existing container, or run a release workflow.


## Template maintenance verification (2026-09-13)

Scope: M5 native Clash input and lifecycle, M6 pinned cache fallback. Owner:
main implementation lane; three read-only review lanes covered storage/cache,
UI/acceptance and native parsing/security. All accepted findings were verified
and closed. No database migration, production-state mutation or image release
is part of this slice.

- `cargo fmt --all -- --check`, all-target/all-feature `cargo check` and
  `cargo clippy -- -D warnings`: pass. Doc tests: 14 suites, zero examples.
- Full `cargo test --locked --all-targets --all-features`: 90 suites,
  1,025 passed, zero failed, 8 ignored. This includes the revised insert-conflict
  fault injection (version numbers are now allocated transactionally) and
  controlled deletion/rollback serialization. Proxy variables were unset for
  direct loopback tests; TMPDIR used ignored repository scratch storage.
- Native Mihomo routing check: pass with checksum-pinned Mihomo v1.19.0,
  default example and advanced file-rule-provider/DNS/logical-rule/regex fixture.
  This explicitly runs one of the normally ignored tests. Other external
  clients, full protocol validator suites and long soak are not run for this
  slice; these results do not claim end-to-end proxy connectivity.
- Functional matrix: 48 passed, 4 workers, no retries, real isolated servers,
  SQLite and production WASM. Stronger existing-key/order and same-parameter
  failure assertions: 3 affected cases passed. After removing template compiler
  warnings, rebuilt WASM and reran 10 affected desktop/mobile template and
  ordering cases: all passed. Screenshots verified editor/preview sizing,
  scrolling and reachable controls; no browser page errors were reported.
- Existing Playwright suite: 16 passed. Fixture lifecycle: 3 passed.
- Docs/acceptance: 157 cases, 412 verified proof references; architecture gate:
  15 crates passed; CI tooling: 17 unit tests passed. OpenAPI regenerated from
  the current binary and byte-compared with a second export.
- Dependency audit: advisories/bans/licenses/sources pass. The first advisory
  fetch had a TLS interruption; retry without proxy variables succeeded.

Transient command logs are `/tmp/deve-sub-templates-*.log`; functional test
artifacts are under ignored `tests/e2e/test-results/functional-*`. Those local
paths are execution receipts, not durable CI artifact links. Authoritative
repeatable commands and proof entrypoints are retained in the functional
matrix and `tests/acceptance/matrix.yaml`.

## M4 manual category navigation — 2026-09-13

Owner: main agent; one read-only review lane checked category identity, UI state,
pagination and acceptance evidence. Scope: Web node organization, translations,
styles and documentation; no backend schema/API shape or release change.

- Reproduction: a real isolated server with three manual tags (one unassigned)
  exposed only assigned tags through the old dropdown. The new visible-category
  regression failed before the change and passed with the complete tag catalog.
- Functional matrix: 62 passed, 4 workers, zero retries on the final production
  WASM, including 14 new desktop/mobile category checks. Coverage includes empty
  categories, multi-tag counts, rename, removing the last member, deletion, inline
  creation followed by cancellation, pagination, controlled late success/failure,
  error recovery and selection clearing. Adding the 768px viewport assertion
  then rerunning both layout cases: 2 passed.
- Existing Playwright regression: 16 passed, including 10,000-node virtualization,
  language, themes, keyboard navigation, mobile and authentication. Real browser
  screenshots were inspected at desktop, Pixel 5 and tablet widths. Page identity,
  meaningful content, layout, reachable controls and keyboard selection passed;
  no unexpected page exceptions or normal-flow console errors. Injected HTTP 500s
  are expected only in controlled recovery/ordering cases. Browser plugin was
  unavailable; the existing Playwright runner used isolated loopback servers.
- Rust gates: fmt, check, Clippy with `-D warnings`, full all-targets/all-features
  tests and doc tests passed. Full tests: 90 suites, 1,025 passed, 8 ignored.
  Dependency audit: advisories/bans/licenses/sources passed. CSS and release WASM
  builds passed; pre-existing Dioxus component naming warnings remain.
- Docs/acceptance: 157 cases, 420 verified proof references. Architecture gate:
  15 crates passed, including new files and the 500-line fuse. Node translations
  were extracted into their own module; all previous translations remain intact
  except the superseded dropdown label. CI tooling: 17 unit tests passed.
- Read-only review: no unresolved blocker. Initial ordering test route ownership
  was corrected and both delayed-success/delayed-failure paths passed afterwards.
  Final changed/untracked file checks and `git diff --check` passed.

Category counts describe loaded nodes before other filters; the catalog is
complete even if a category's nodes are on a later page. Controlled small node
pages prove this UI boundary without claiming full-database counts. Other browser
engines, external proxy clients, long soak and Docker publishing were not run for
this UI slice. Transient logs use `/tmp/deve-sub-categories-*.log`; browser artifacts
use the runner's ignored per-run directories and `/tmp/deve-sub-categories-*.png`.

## M4 category review fixes — 2026-09-13

Review scope: c42c0b0 and its node-page call paths. Main agent owns fixes;
two fresh read-only review lanes checked the same scope independently. Three
accepted P2 findings were fixed: refresh retaining unloaded/out-of-category
batch targets, late enable/disable completion clearing newer selection, and
node-page failure hiding previously loaded rows and the retry control.

- Before fixes: four real-browser regressions failed on the committed WASM.
  Membership changes used real API requests; pagination and delayed requests
  controlled only transport. One reviewer independently captured the erroneous
  batch target for both membership changes and first-page refresh.
- After fixes: focused category/organization suite 36 passed, including five
  new scenarios on desktop and mobile. Full functional suite: 72 passed,
  4 workers, zero retries. Existing browser suite: 16 passed, including the
  10,000-node virtual list. Same-ID deselect/reselect proves intent revision
  protection, while an unchanged selection still clears on successful completion.
- Rust: 90 suites, 1,025 passed, 8 ignored. fmt, check, strict Clippy and doc tests
  passed; CSS/release WASM build passed. Dependency audit passed. Docs gate:
  157 cases, 427 proof references; architecture gate: 15 crates including all
  new files; CI tooling: 17 tests passed. No schema or API changes.
- Final review: both lanes report no blocker. The independent browser lane
  reran its two original reproductions successfully, with no page exceptions.
  The main agent verified every accepted finding and the final changed/untracked
  diff. Plan wording explicitly limits asynchronous selection cleanup ownership
  to batch enable/disable; tag dialogs continue their existing modal workflow.

Transient evidence is `/tmp/deve-sub-category-review-*.log` and ignored per-run
browser artifacts. This slice does not claim a whole-repository audit, other
browser-engine coverage, long soak, deployment or Docker image publication.

## M8 integration build input correction — 2026-09-13

PR #3 integration CI exposed a source-image build failure: the Web template
editor embeds `examples/templates/clash-routing.yaml`, but the Docker source
stage omitted that directory. The native checkout's WASM and browser tests
passed because the file was available outside the container. The source stage
now copies the template presets before either build branch executes.

The original failure is recorded in GitHub Actions run `34793505608`, Docker
job `103822662218`: `include_str!` could not read the preset under `/build`.
Existing Docker CI owns the regression path: compile the real frontend, boot
the image, verify environment bootstrap, bounded log rotation and health.
This correction changes build inputs only; the M8 release contract and Rust
behavior remain unchanged. The PR's subsequent CI result is the acceptance
receipt; no image publication or production deployment is asserted here.

## M4/M6/M11 independent durability audit fixes — 2026-09-13

Owner: main agent; one independent read-only reviewer audited main
`c3a32c5663b5e3aa36c0347f3ddab6cf6bcae030` and reviewed the resulting fixes.
Scope: CLI restore, source scheduler/cancel API, SQLite generation retention,
their tests and governing documentation. No schema migration, dependency change,
real-data maintenance, release or production deployment is part of this slice.

Three P1 findings were accepted after the main agent independently reran each
baseline binary reproduction:

- BACKUP-003: a previous restore's same-named WAL replaced archived contents
  even though row counts and integrity passed. Each attempt now uses a private,
  unique staging directory on the target filesystem. The final real CLI restores
  `BACKUP_EXPECTED`, preserves the old crash WAL and removes its own staging;
  failed verification preserves the original target. The two new Rust regression
  cases failed before the fix; the complete focused backup suite passed 13 cases.
- OUT-014: nine distinct subscriptions sharing a template caused the first
  selector's sole last-good cache to be evicted; an outage then returned 503.
  Retention now protects matching lenient results for persisted subscriptions,
  including pins and disabled subscriptions, plus active output and eight extra
  candidates. The final real HTTP reproduction retains all nine results and
  returns 200 after the outage. Two storage regressions failed before the fix;
  tests cover repeated generations, shared/changed selectors, disable/delete,
  pins and strict-mode separation. The new API case concurrently generates twelve
  distinct typed selectors and verifies each exact fallback after disabling nodes.
- SRC-009: cancelling an automatic refresh reported success and released its
  lease while its unsignalled runner still published. Scheduled and manual jobs
  now share cancellation registration; missing registration returns retryable 503
  without changing status or lease. The two regression cases failed before the
  fix. The final default scheduler reproduction cancels during blocked Fetching,
  then releases the upstream response: final state is Cancelled with zero new
  snapshots. Tests also cover registration cleanup and a successful replacement.

Final local verification: fmt, check, strict Clippy, all-targets/all-features Rust
tests (92 suites, 1,031 passed, 8 ignored), doc tests and dependency audit passed.
After adding explicit worker-exit synchronization to a test, fmt/Clippy and all
10 source-refresh API tests passed again. The functional matrix passed 73 cases
with 4 workers and zero retries using the final binary and unchanged production
WASM. Docs/acceptance passed 157 cases and 434 proof references; architecture
passed 15 crates including untracked files; CI tooling passed 17 tests. OpenAPI
was generated from the final binary and contains the new cancel 503 response.
The same independent reviewer closed all findings without a new blocker and
checked the cache query plan against the migrated schema.

Transient reproduction and test logs use `/tmp/deve-sub-strict-*.log`; the
original reviewer report and re-review are `/tmp/deve-sub-strict-audit-*.md`.
Browser plugin is unavailable; the existing Playwright runner supplied the
functional regression. Real power-loss durability, large-scale retention latency,
external proxy clients, other browser engines and long-running soak were not
tested locally. This bounded audit does not assert that the entire project is
defect-free. PR CI owns the subsequent Docker/build integration checks.

## M4/M7 background job lifecycle fixes — 2026-09-13

Owner: main agent; the same independent read-only reviewer audited and reviewed
the fixes against main `371da6af318b1b1e7161b955f19fa193b9076250`.
Scope: source scheduler shutdown, probe history persistence, their tests and
governing documentation. No schema migration, dependency or API shape change,
real-data maintenance, release or deployment is part of this slice.

Two findings were accepted after independent baseline reproduction:

- SRC-003/SRC-009: shutdown cancelled the active source refreshes but still
  admitted queued sources with fresh cancellation flags. The scheduler now
  stops admission during a tick and drains its bounded active group. An already
  pending durable start finishes and observes cancellation before fetching.
  Three new regression cases failed on the baseline and passed after the fix;
  the scheduler suite passed all seven cases. A real CLI SIGTERM reproduction
  with nine due sources changed from nine fetches, five new snapshots and five
  completed/four cancelled jobs to four fetches, zero new snapshots and four
  cancelled jobs, with zero unfinished jobs.
- NODE-012: a missing or concurrently deleted node rolled back valid peers'
  latency history, while the run still reported Completed. Missing nodes now
  report skipped; a node deleted after measurement only loses its own history.
  Eligible records commit atomically, and other persistence errors produce
  Failed while retaining measurement diagnostics. Three new real API/SQLite
  tests failed before the fix and passed afterward, covering missing nodes,
  deletion during concurrent measurement and an injected second-insert failure.
  The original real API reproduction now retains the valid node's one history
  record instead of zero and marks the missing node skipped.

Final local verification: fmt, check, strict Clippy, all-targets/all-features Rust
tests (92 suites, 1,037 passed, 8 ignored), doc tests and dependency audit passed.
Docs/acceptance passed 157 cases and 440 proof references; architecture passed
15 crates including untracked files; CI tooling passed 17 tests. OpenAPI was
generated from the final binary. The independent reviewer closed both findings
without a remaining blocker and verified all six before/after regressions.

Transient reproduction and test logs use `/tmp/deve-sub-lifecycle-*.log`;
the final read-only review is
`/tmp/deve-sub-background-job-lifecycle-rereview.md`. No frontend source changed;
browser/WASM/Docker integration is delegated to the subsequent PR CI. Real
power-loss, permanently unwritable storage and long-running soak were not
exercised locally. If storage cannot persist any status, terminal recording
remains best effort and relies on the existing startup recovery path. The
bounded concurrent tests do not exhaust all possible interleavings.

## M5/M6 generation boundaries and concurrent short codes — 2026-09-14

Owner: main agent; one independent read-only reviewer audited and reviewed the
fixes against main `174986ec5ce98b0983eeb30924fb617c88896037`.
Scope: GEN-006, GEN-015 and OUT-013, including their plans, contracts, generated
OpenAPI and regression matrix. No dependency, schema migration, real-data
maintenance, release or deployment is part of this slice.

Three findings were accepted after the main agent reproduced them independently:

- P1 / GEN-006: explicit and quick groups expanded a fixed subscription from
  selected node A to unselected node B. Groups now stay within the effective
  fixed or dynamic selection, report explicit references as `outside_selection`,
  and preserve nested group references. Empty Mihomo groups cannot publish.
- P1 / GEN-015: lenient generation published unsupported Mihomo group types,
  replaced the active good output and failed real client validation. Both modes
  and preview now reject unsupported groups with 422 `incompatible_groups`.
  Active good output and delivery fallback remain unchanged on failure.
- P2 / OUT-013: concurrent regeneration used a stale old-code ID and exhausted
  collision retries against the subscription uniqueness constraint. Replacement
  now deletes the current subscription-owned row as the first write in its
  atomic transaction. The real HTTP test changed from 26 failures in 36 requests
  to 36 successes; exactly one code remains, every prior code returns 404 and the
  current code returns 200. Existing code-collision rollback still passes.

Generation cache keys now include a semantics revision. Old rows remain stored
for normal retention but cannot be served through direct, active or fallback
lookups. Real same-database upgrade testing covers an old pinned cache that
included B: it is regenerated and returns 200 without B. Old invalid active
output is unavailable; if regeneration fails before any current valid cache
exists, delivery returns 503. After rebuilding, a later invalid edit preserves
the current good fallback. Both rebuilt and fallback configurations pass the
installed Mihomo v1.19.0 validator. This deliberately avoids trusting unsafe
legacy output during an upgrade.

All eight new regression tests failed before their respective fixes. Local
baseline checks passed: fmt, check, strict Clippy, all-targets/all-features Rust
tests (92 suites, 1,045 passed, 8 ignored), doc tests and dependency audit. After
the final selected-ID deduplication adjustment, fmt and strict Clippy passed
again, as did the affected generation suite (21 tests), delivery and template
API suites (47 tests), binary build, both real API/upgrade reproductions and
generated OpenAPI comparison. Docs/acceptance passed 157 cases and 448 proof
references; architecture passed 15 crates including untracked files; CI tooling
passed 17 tests. The same reviewer closed all accepted findings with no blocker.

Transient logs use `/tmp/deve-sub-link-review-*.log`; the final read-only review
is `/tmp/deve-sub-link-review-rereview.md`. No frontend source changed; browser,
WASM and Docker integration remain checks for the subsequent PR CI. Real power
loss, long-running soak and every output-profile client were not tested locally.
The bounded concurrent scenarios do not exhaust all possible interleavings.

## M4/M5 independent imports and source cache invalidation — 2026-09-14

Owner: main agent; one independent read-only reviewer audited and reviewed the
fixes against main `f2ef4f6d738a9c639f30a4bfc0e42646cc0960a7`.
Scope: SRC-003, NODE-001/NODE-011 and GEN-015, with their plans, contracts and
regression matrix. No schema migration, dependency, API shape, frontend source,
real-data maintenance, release or deployment change is part of this slice.

- P1 / NODE-011: a remote refresh withdrew an independently imported manual
  node, making fixed-node generation fail. Inserts, active duplicates and
  missing reimports now retain independent provenance in the existing stored
  label. Remote-only labels still derive from bindings; a remote source named
  `manual` does not acquire independent membership. Repeated removal and a
  concurrent import/refresh preserve the ID, credentials, tags and overrides.
- P2 / GEN-015: source rename/deletion changed live filter resolution without
  changing the cache key, so generation returned stale output. Source mutation
  and pool-revision invalidation now commit together; an injected revision
  failure rolls back source metadata and cascading bindings. The source filter
  retains its existing effective-label semantics. Generation semantics v3
  rejects v2 cached output, including active and fallback lookups, while current
  valid output remains available as explicit failure fallback.
- P2 / SRC-003: main CI run `34804296116` exposed a scheduler test that stopped
  the task after a fixed 150ms before it necessarily refreshed anything. A
  controlled 350ms SQLite writer reproduced the failure; waiting for durable
  completion passes under the same contention. Negative eligibility tests now
  include an eligible control; completion and shutdown waits are bounded and
  task exits checked. Production scheduler behavior is unchanged.

Eight new regression cases failed before their respective fixes; the remote
source named `manual` control already passed. Real API reproduction now keeps
manual nodes usable in all three import orders, with identity and user edits
intact. Renaming/deleting a source advances revision and fresh generation
rejects the empty selection instead of returning the old cache. Same-database
upgrade testing rejects stale v2 active output and regenerates under current
rules. Historical missing flags and discarded manual provenance are not
automatically repaired: explicit reimport restores the fixture's original ID.

Final local verification passed: fmt, check, strict Clippy, all-targets and
all-features Rust tests (92 suites, 1,054 passed, 0 failed, 8 ignored), doc tests,
dependency audit and 17 CI-tooling tests. Docs/acceptance passed 157 cases and
458 proof references; architecture passed 15 crates including all three new
test modules. Generated OpenAPI has no diff. The same independent reviewer
closed both production findings without a remaining blocker; its documentation
suggestion about historical missing nodes was applied.

The Browser plugin was unavailable, so the existing Playwright harness ran
against the rebuilt binary and existing Web assets: all 73 functional cases
passed with four workers and no retries, including desktop/mobile flows.
Category screenshots at desktop, tablet and mobile widths were also captured
in the earlier 36-case targeted pass; desktop and mobile images were inspected.
Raw evidence uses `/tmp/deve-sub-node-review-*.log`; final review is
`/tmp/deve-sub-node-review-rereview.md`. Docker/WASM integration and published
branch checks belong to the subsequent PR CI. Real power loss, long-running
soak, every concurrency interleaving and every external client were not tested
locally; this bounded review does not establish that the whole project is free
of defects.

## M4/M5/M6 explicit source withdrawal — 2026-09-15

Owner: main agent; one independent read-only reviewer reviewed the complete
tracked and new-file slice against main
`8b06f0a22873a236a28752264dc94e54c0ef1fe7`. Scope: SRC-001, NODE-011,
GEN-006/015, OUT-008/014 and DEPLOY-001. No real-data maintenance, release or
deployment was performed.

- Source deletion now atomically withdraws exclusive remote nodes, retains
  shared and independently imported nodes, and advances a persistent cache
  withdrawal floor. Injected failure rolls back all changes; concurrent manual
  import preserves identity and user edits. Cache reads, delayed writes and
  activation cannot cross the floor. Current post-deletion output remains
  eligible for later ordinary failure fallback and bounded retention.
- Native Clash and V3 groups retain their names and inbound routes when their
  members disappear. If usable selected nodes remain, an empty group becomes
  select + REJECT. Native dynamic membership is resolved with bounded matching
  and removed from emitted groups so the client cannot exclude the sentinel or
  silently select DIRECT. Overall empty selection returns 503 on public URLs;
  unknown names and invalid filters still fail explicitly. DNS policy order,
  original templates and fixed selection boundaries are preserved.
- The reviewer found surviving nodes' old ID-qualified names could become
  unresolved when deletion removed a naming collision. Parent reproduced and
  fixed ordinary and secondary collision aliases, including the corresponding
  withdrawn-node case. Three before/after reproductions cover this finding;
  exact current names retain priority and aliases cannot expand selection.
- Migration 0028 repairs previously orphaned remote-only records without
  deleting their IDs, encrypted fields, tags or overrides. The recovery test
  builds schema 0027, keeps a backup, upgrades both copies and verifies repeated
  migration is stable. It does not run an old application binary through an
  encrypted-data upgrade. Discarded historical manual provenance still requires
  explicit reimport. The global floor conservatively rebuilds unrelated cached
  selections too.
- The dependency gate detected RUSTSEC-2026-0285, published during this round.
  A separate dependency commit raises rustls to 0.23.45 and its required webpki
  dependency to 0.103.15; the updated audit passes. The fix was checked against
  the [official Rustls advisory](https://github.com/rustls/rustls/security/advisories/GHSA-2mjx-qc3c-rqvc).

Local verification: fmt, check, strict Clippy, all-targets/all-features Rust
tests (93 suites, 1,070 passed, 0 failed, 8 ignored), doc tests and dependency
audit passed. After the last alias regression was added, the affected generation
suite passed all 32 tests and Clippy, check and the binary build passed again.
Delivery/template HTTP suites passed 49 tests. Docs/acceptance passed 157 cases
and 476 proof references; architecture passed 15 crates including untracked
files; CI tooling passed 17 tests. OpenAPI was regenerated from the binary and
adds the admin generation-invalidated 409 response. The independent reviewer
closed the accepted finding with no unresolved blocker.

The fresh binary's real HTTP path passed remote refresh, exclusive/shared/manual
deletion, dynamic and fixed/pinned delivery, token/short/temporary URLs, old and
new ETags, and a restart against the same database. Seven checksum-pinned Mihomo
v1.19.0 cases passed both configuration validation and live group membership
inspection, including nested groups, lookaround, sentinel exclusions and the
original versus materialized membership control.

The rebuilt WASM frontend passed 15 API and 58 desktop/mobile functional cases
with four workers and no retries. Browser plugin was unavailable; local UI
testing used existing Chromium build 1243 via a temporary Playwright config
because the project's build 1234 was absent and its download was slow. PR CI
retains the project-selected browser. Separate real desktop/mobile deletion
smokes verified the revised confirmation, successful deletion and no JavaScript
exceptions; both screenshots were inspected. A smoke locator initially assumed
a dialog role absent from the existing component; the harness was corrected
after inspecting the rendered DOM.

Transient evidence uses `/tmp/deve-sub-withdrawal-*.log`, with final review at
`/tmp/deve-sub-withdrawal-final-review.md`. PR CI owns subsequent Docker and
complete integration checks. No ARM64 runtime, real power loss, long-running
soak or exhaustive concurrency interleavings were tested locally. The checked
regex deadline is not hard preemption of a database await or an individual
match. Clients receive the update on their next pull; already downloaded
configurations remain outside server control.


## Global quality and performance slice — 2026-09-22

Base: `23cf9ee`; branch: `fix/global-quality-performance`. Scope: M4/M5/M7/M8,
SRC-001, SEC-003, PROBE-002, NODE-018, GEN-005/006/007/008/011/012,
UI-009/010 and ADR-0008. Main agent integrated and independently verified the
findings; backend, CI and UI owners worked in separate directories. The CI
reviewer independently closed the backend, proxy, source-secret and UI lanes;
main reviewed CI. No accepted blocker remains.

Results and limits are detailed in the
[global quality report](../report/2026-09-22-global-quality.md):

- `cargo fmt --all -- --check`, locked workspace check and strict Clippy with
  all targets/features passed. Full locked workspace tests exited 0: 97 test
  targets, 1,100 passed, 0 failed, 8 explicitly ignored cases: 7 require
  external validators and 1 is the separately executed real-process soak.
  Benchmark smoke also passed. The isolated proxy test repeats itself in a
  child process; that child summary is excluded from these totals. A prior
  run printed successful suites but the executor returned 143; the complete
  command was rerun independently to obtain the confirmed exit 0.
- Doc tests passed (14 library crates, no executable examples). `cargo deny
  --locked check` passed advisories, bans, licenses and sources. Current release
  CLI and WASM built; CSS regeneration was byte-identical and release-generated
  OpenAPI matched the committed projection. Existing WASM warnings remain.
- Docs/acceptance: 157 cases, 496 verified proof references, 150 pass and 7
  historical not-run rows. Architecture: 16 classified crates and 9 mutation
  tests. CI Rust tool: 17 tests and live inventory of 9 Rust shards / 16
  packages / 4 browser lanes. Python tooling: 11 tests. `actionlint ci.yml`
  passed. Collection proved the functional API/desktop/mobile partition is
  disjoint and complete (15 + 31 + 31).
- Final release CLI plus rebuilt WASM: all 77 functional cases passed in 81.81s
  with two workers, then all 16 legacy cases passed in 31.17s; zero retries,
  zero flaky and zero skipped. Existing deadlines were retained. Chromium
  build 1234 (151.0.7922.34) was available as the full browser; temporary local
  configs selected that channel and separate evidence paths. CI retains its
  browser installation. Three process-lifecycle cases passed separately.
  Source dialog and completed mobile screenshots were inspected. The initial
  overloaded debug run had two timeouts; the report preserves those conditions.
- A 90-second real debug-process soak completed 502 cycles / 2,450 requests,
  zero unexpected failures, zero ERROR/task panics and zero final tracked jobs;
  FD tail stayed at 24, RSS tail about 26–32 MiB. This is bounded lifecycle
  evidence, not proof of long-term absence of leaks.

Reproduction entry points remain the commands above, `tests/e2e/functional.config.ts`,
`tests/e2e/playwright.config.ts`, `tests/e2e/lifecycle.config.ts` and
`scripts/perf/soak.py`. Transient logs use `/tmp/deve-sub-quality-*`; benchmark
samples live under `target/criterion/generate_*/generate/fixed-16-uncached/`.
The report records methodology rather than promising those temporary files
are archived.

No push, release, deployment or GitHub settings change was performed. Remote
Actions timing/cancellation, Docker/ARM64 runtime, signed-update paths and
external-validator binaries were not run locally in this slice. Existing
not-run performance-budget rows remain not-run despite benchmark smoke.
Branding configuration drift is explicitly retained in the report as follow-up.

## Installed validators and default-browser follow-up (2026-09-22)

This follow-up binds M8 DEPLOY-003/004/005 to the shared runtime smoke and
extends the ADR-0008 static CI inventory. The main owner changed the workflow,
Rust inventory and evidence; backend owned the smoke and reviewed CI; the UI
reviewer independently tested the smoke's HTTP deadline and real browser path.

- Actual installed Mihomo 1.19.0, sing-box 1.13.14 and Xray 26.3.27 passed all
  seven ignored emitter validator tests (3 + 2 + 2), with zero skips. Run the
  `out001_mihomo_check`, `out003_singbox_check` and `out004_xray_check` test
  targets with the installed validator directory on PATH and
  `-- --ignored --test-threads=1`. This proves fixture configuration validation,
  not complete external protocol/network compatibility.
- Original Playwright configs with default Headless Shell build 1234 passed
  77 functional, 16 legacy and 3 lifecycle tests: 94.253s, 38.8s and 0.774s.
  No channel override, relaxed timeout, retry, flaky or skipped test. Browser
  processes, test services and temporary E2E directories were removed.
- The full current-source amd64 Docker image built successfully after a
  Debian HTTP 502 failure and one unchanged-command retry. Production sources
  match `e33114e`; image ID:
  `sha256:c27921b3f46e4bb71b5b9191f824b4e6d2e9069429720ef3c93b912f8afd3c8e`.
  Default Docker health became healthy in 5.751s; all three HTTP checks, UID
  1000 and zero anonymous volumes passed. Bootstrap/login/recreation/rejected
  invalid credentials and 45,000-record bounded log rotation also passed.
  These are local source-build results, not publication of a new image.
- A real browser against that Docker image completed Web setup/login and
  source create/rename-with-omitted-URL/reload/delete. WASM loaded with the
  correct MIME type; no JavaScript exception occurred. Desktop and 390px
  mobile screenshots were inspected. Container/browser/profile cleanup passed.
- ARM64 source build failed before application execution: runtime-stage
  `/bin/sh` returned `exec format error`. The Docker Desktop builder lists
  ARM64 but local emulation does not execute it. No privileged binfmt changes
  were made. DEPLOY-004 is blocked; DEPLOY-005 also remains blocked because M8
  requires both architecture healthchecks, despite the passing amd64 result.
  CI config includes QEMU and now loads and exercises both architecture images,
  retaining either runtime failure.
- The new smoke checks the unchanged image healthcheck and a 60-second
  healthy deadline, uses loopback/tmpfs and removes only its labeled container.
  Wrong architecture and handled termination were tested using an old local
  image solely as harness evidence. A real slow stream reproduced the old
  socket-timeout gap; a whole-request deadline now fails it at about 5s.
  Two short loopback regression tests cover slow/normal bodies and restored
  alarm state. Old-image smoke results do not certify current product source.
- Final affected checks passed: Rust CI tool 19 tests; live inventory of 9
  shards / 16 packages / 4 browser lanes; Python CI 11, architecture 9,
  soak harness 1 and HTTP deadline 2 tests; fmt, workspace strict Clippy,
  doc tests and actionlint. Docs/acceptance: 157 cases, 151 pass, 2 blocked,
  4 not-run, 497 verified pass-proof references. Prior full product Rust
  tests remain applicable because production sources did not change here.

Raw transient evidence uses `/tmp/deve-sub-followup-*` and
`/tmp/deve-sub-docker-web-smoke-20260922-*`. The
[report](../report/2026-09-22-global-quality.md) records limits and conditions.
Signed-update VM checks, 10k-node performance budgets and remote Actions are
still not-run. No push, release or GitHub settings change occurred.

## ARM64 execution after authorized emulator registration (2026-09-22)

This follow-up closes the local M8 DEPLOY-004/005 execution blocker above.
The owner is the main agent; backend independently reviews the two-architecture
evidence, CI owns build/runtime execution and UI owns the real browser smoke.
Only acceptance projections change; product Rust sources and the CI workflow
are unchanged. No blueprint change or new feature is introduced.

With explicit user authorization, `tonistiigi/binfmt` at digest
`sha256:400a4873b838d1b89194d982c45e5fb3cda4593fbfd7e08a02e76b03b21166f0`
registered only ARM64 through a privileged container. The command exited 0;
`qemu-aarch64` is enabled with `POCF` flags. Its temporary installation container
was removed, while the handler registration remains active. Execution is QEMU
user-mode on the x86_64 Docker Desktop/WSL2 host, not native ARM hardware.

- A complete source build at `4d128cf` exited 0 in 844.966s. Production sources
  match the preceding amd64 `e33114e` build. The inspected image is linux/arm64,
  tag `deve-sub:arm64-authorized-4d128cf`, image ID
  `sha256:0587e18c0e384166a96407b5bf7a004580a673dd1c3540a2b818ef2303c928dc`.
  The previously failing ARM64 shell/runtime layer now executes successfully.
- `python3 scripts/tests/test_docker_health.py --image
  deve-sub:arm64-authorized-4d128cf --platform linux/arm64` exited 0. Default
  entrypoint and internal healthcheck were unchanged: Docker healthy in
  6.922s, live/ready/Web all 200, UID 1000, zero anonymous volumes and owned
  container removed. Together with the same-source amd64 5.751s result, both
  architectures meet M8's 60s requirement.
- With `DOCKER_DEFAULT_PLATFORM=linux/arm64`, the existing bootstrap and
  logging scripts exited 0 in 38.498s and 5.737s. Environment/Web setup and
  login, recreation preserving original credentials, and three invalid
  bootstrap cases passed. Log rotation kept 26,567,322 bytes after 45,000
  records; old records were discarded and the latest ending was preserved.
  Independent cleanup checks found no owned test container, volume or network.
- Default Headless Shell 1234 against that ARM64 image completed Web setup,
  login and source create/rename-with-omitted-URL/reload/delete. WASM loaded
  with the correct MIME type; JavaScript exceptions were zero. Desktop and
  mobile screenshots were inspected. Its unmodified healthcheck passed in
  7.047s; the browser journey took 2.934s. Container, browser process and
  temporary profile cleanup passed, with existing deadlines and no retries.

DEPLOY-004/005 now pass, and the 005 assertion explicitly requires both
architectures. Docs/acceptance gates passed: 157 cases, 153 pass, 0 blocked,
4 not-run and 499 verified pass-proof references; generated TSV is consistent.
The unchanged Rust baseline was not repeated for these evidence-only edits.
Logs use `/tmp/deve-sub-arm64-authorized-*` and
`/tmp/deve-sub-arm64-docker-web-smoke-20260922-*`. Prior failed-build evidence
is retained. This does not establish native ARM performance or remote CI timing;
signed-update VM checks and 10k-node performance budgets remain not-run.
No push, image publication or GitHub settings change occurred.


## 2026-09-24 — global review and regression closure

Scope: M4 source leases/validator invalidation/publication, M6 subscription
integer bounds and pending drafts, M11 explicit backup keys, and installer /
release workflow boundaries. Findings, ownership and limits are recorded in
[the review report](../report/2026-09-24-global-review.md). No remote CI,
release, new Docker build or native VM run is claimed in this round.

Executed against the final review workspace:

- `cargo test --locked --workspace --all-targets --all-features`: 1,113 passed,
  0 failed, 8 explicitly ignored; 21 Criterion test-mode scenarios succeeded.
  After the final private helper extraction, refresh_source 21/21 and server
  source_management + subscription_management 29/29 passed again.
- fmt, all-target/all-feature check, strict Clippy, doc tests, architecture,
  and `cargo deny --locked check` passed. Generated OpenAPI was exported from
  CLI; docs gate verified 157 cases and 508 symbol/file references.
- Rust CI tests 20/20; `python3 -m unittest discover -s scripts/ci/tests` 14/14;
  architecture, Docker deadline and soak harness regressions 12/12. Inventory:
  9 Rust shards, 16 packages, 4 browser lanes. Installer shell syntax passed.
- Final optimized native binary and production WASM with unmodified Chromium
  configs: functional 83/83 (80.785s, 2 workers), legacy 16/16 (30.1s), lifecycle
  3/3 (0.585s). Zero retries/flaky/skipped, original deadlines. Desktop/mobile
  screenshots of invalid and failed drafts were inspected. Run identifiers:
  `review-global-20260924-final` and `review-ui-boundary-20260924`.
- `python3 scripts/tests/test_install.py --required --binary
  target/release/deve-sub --web-dir apps/web/dist`: 13/13 in 79.446s. bubblewrap
  owns filesystem/PID isolation; service account and systemd are simulated,
  with actual CLI/Web/HTTP. This supplements DEPLOY-002 historical native-VM
  evidence and does not repeat that VM claim.
- Explicit emitter validator tests 7/7 with Mihomo 1.19.0, sing-box 1.13.14,
  Xray 26.3.27 on PATH (`--ignored --test-threads=1`). Fixture format loading
  and rejection do not establish live proxy connectivity.
- `python3 scripts/perf/soak.py --binary target/release/deve-sub --seconds 90
  --require-telemetry`: PASS, 90.027s, 2,698 cycles, 12,691 requests, zero
  unexpected failures/error logs/task panics, tracked jobs zero after shutdown.
  RSS 40.18→46.86 MiB and FD 16→24; the final FD interval stayed at 24 while
  RSS still grew slightly. This short run does not prove absence of long-term
  leaks. History rows grow with test operations; WAL peaked at about 4.07 MiB.

Normal Cargo invocation still reports eight ignores honestly; the seven client
checks and the real-process soak were run separately above. Local actionlint
rejects the existing `concurrency.queue: max` field because its schema is older;
all other checks passed with only that exact diagnostic excluded. No workflow
field was weakened to satisfy the older tool.

Matrix remains 153 historically evidenced pass and 4 not-run; this is not a
claim that every historical deployment/platform test ran again. Local logs use
`/tmp/deve-sub-review-*`; the report retains durable conditions/results.

## Signed updater process acceptance (2026-09-24)

`scripts/tests/test_signed_update.py` supplements UPDATE-001/002 with real
released binaries and the unchanged embedded production verification key.
The signed v0.1.2 assets downloaded from GitHub passed all three paths from the
released v0.1.1 binary: authenticated replacement and running v0.1.2 health;
HTTP 200 from a stale v0.1.1 process causing actual file rollback and a healthy
v0.1.1 restart; and a tampered signature refusing before replacement/restart.
The harness verifies exact binary hashes, running versions and restart counts.
It never accepts unsigned assets or requires a private signing key.

```sh
python3 scripts/tests/test_signed_update.py \
  --assets /path/to/signed-release-assets \
  --previous-binary /path/to/previous-release/deve-sub-linux-amd64
```

Use `--updater /path/to/candidate/deve-sub` to exercise the candidate CLI itself;
the default exercises the previous release's real upgrade path. The asset
folder requires the native binary, `deve-sub-manifest.json` and its raw `.sig`.
Use different old/target versions so a stale process cannot satisfy the target
version check. Headless server processes and files live in a temporary
bubblewrap mount/PID namespace; `systemctl` is a controlled shim. This does not
prove real systemd job behavior, Web asset replacement or database rollback.
UPDATE-001/002 therefore retain `not-run` at their original VM layer. No QEMU,
qemu-img, cloud-localds or genisoimage executable was available on this host;
no tools or host services were installed or changed for this supplemental check.


## v0.1.3 release preparation — installer CI isolation follow-up

The versioned 0.1.3 workspace passed the complete local Rust baseline again:
1,113 tests, 8 explicit ignores, strict Clippy, doc tests, docs/architecture and
inventory gates. Native and Web release builds passed; source/subscription
form smoke passed 10/10 and the new updater passed all three signed historical
asset paths. No third-party dependency or database migration changed.

The first remote PR run [35992549529](https://github.com/Develata/deve-sub/actions/runs/35992549529)
and preflight [35992577933](https://github.com/Develata/deve-sub/actions/runs/35992577933)
failed the legacy lane before executing the installer: bubblewrap could not
traverse the runner-owned checkout after sudo/user-namespace setup. The harness
now copies the actual install script alongside its other inputs into its owned
`/tmp` fixture before namespace entry and does not mount the checkout. It does
not relax host permissions, remove isolation, or skip installer assertions.

The new checkout-independence regression failed on the old harness and the
fixed complete installer suite passed 14/14 in 91.204s. This local regression
proves independence from checkout access; the precise UID permission failure
was observed in the remote logs. Independent review confirmed the mount/input
boundary. Remote follow-up results remain attached to
[PR #13](https://github.com/Develata/deve-sub/pull/13) and its release preflight;
local success alone does not promote the candidate to a release.

## Bounded dependency and import review (2026-10-13)

Starting `main` was verified against the remote at
`0afc5c15d6f0b724c8799f712fde4841e1972b6c`; work is on
`fix/bounded-quality-2026-10-13`. Scope: Quinn advisory remediation, M4 manual
import (NODE-001, UI-009/010), UI-001 product title, and the existing SQLite
index/restore regression. Main owner implemented and verified; independent
`bounded_review` (GPT-6-astra, max) reviewed the changed slice and real browser
paths. Its pending-result focus finding was reproduced, fixed, and rechecked;
there are no unresolved code review findings. No remote write or deployment
was performed.

Existing defects and bounded changes:

- `quinn-proto` 0.11.16 hit RUSTSEC-2026-0338 through 0342 in
  [scheduled CI 38330711644](https://github.com/Develata/deve-sub/actions/runs/38330711644).
  The lockfile now pins 0.11.18, meeting the combined patched-version minimum.
  No unrelated dependency edge or policy exception changed.
- Whitespace imports previously returned 200 for some formats. They now return
  400 `invalid_input` before persistence. The regression checks ASCII/Unicode
  whitespace, four formats, unchanged pool revision, an empty pool, and a
  subsequent valid import. Import dialogs now retain pending drafts, reject
  repeated submission/dismissal, recover after errors, refresh the list on
  success, and preserve keyboard focus in a bounded scrolling viewport.
- The SQLite test failed on the third baseline repetition and again with a
  deliberately retained pre-migration reader. `EXPLAIN` on that pooled
  connection observed stale schema/statement state. The test now executes a
  real lookup to synchronize schema and prepares an uncached `EXPLAIN`, while
  retaining the exact covering-index assertion on both upgrade and restore.
  This is a test correction, not a database implementation or performance fix.
- The generated page title appended the Dioxus default to `Deve Sub`.
  `index.html` remains its single owner; the build config suppresses the
  appended default and UI-001 asserts the exact resulting title.

Executed evidence (logs retained in the handoff, initially under
`/tmp/deve-sub-review-20261013`):

| Gate | Actual result |
| --- | --- |
| `cargo fmt --all -- --check` | pass |
| `cargo check --locked --workspace --all-targets --all-features` | pass |
| `cargo clippy --locked --workspace --all-targets --all-features -- -D warnings` | pass |
| `cargo test --locked --workspace --all-targets --all-features` | 1,114 passed, 0 failed, 8 ignored; 99 suites |
| `cargo test --locked --workspace --all-features --doc` | pass; 14 library suites, zero runnable examples |
| Node API integration target | 16/16 passed, including the new whitespace regression |
| Final compiled SQLite index regression repeated | 30/30 passed |
| Native debug/release and production WASM builds | pass; existing WASM warnings remain |
| Functional Playwright suite, desktop/mobile/API | 89/89 passed, 3.8 minutes, zero retries |
| Final import/source browser regressions | 10/10 passed, 10.4 seconds, zero retries |
| Existing browser setup/auth/theme/mobile/10k-node suite | 16/16 passed, 32.6 seconds, zero retries |
| Final UI-001 exact-title regression | 1/1 passed, 3.9 seconds |
| Browser process lifecycle suite | 3/3 passed |
| Docs / architecture / generated OpenAPI | pass; 157 cases, 512 references, 16 crates; exported OpenAPI matches byte-for-byte |
| `cargo run --locked -p deve-sub-ci -- inventory` | pass; 9 Rust shards, 16 packages, 4 browser lanes |
| `python3 -m unittest discover -s scripts/ci/tests` | 15/15 passed |
| `cargo deny --locked check` with cargo-deny 0.20.2 | **fail**: RUSTSEC-2024-0449 only; bans, licenses and sources pass |

The 89-case run preceded the final mounted-focus/title changes. The final
production WASM build, 10 affected browser cases, and separate UI-001 run cover
those last changes; the earlier full run is not represented as an exact-final
tree rerun. Functional fixtures assert zero uncaught JavaScript exceptions;
controlled 503/other error responses remain expected fault-injection evidence.
The first legacy attempt with the debug server timed out while seeding 10,000
nodes; the unchanged suite passed with the optimized binary and original
deadlines. This does not establish a performance guarantee.

Environment and remaining non-pass states:

- Official Playwright Chromium installation reached `cdn.playwright.dev` but
  redirected to `storage.googleapis.com`, which returned a domain-policy 403.
  No network permission was expanded. Browser evidence uses existing system
  Chromium 154.0.8037.57 with Playwright 1.62.1 via temporary configs; bundled
  Chromium 151, other engines and screen readers were not tested. Desktop,
  Pixel 5 and a 390×420 CSS-pixel viewport were exercised and screenshots
  inspected; no blank page or framework error overlay was observed.
- [RUSTSEC-2024-0449](https://rustsec.org/advisories/RUSTSEC-2024-0449.html)
  reports `unsafe-libyaml` unmaintained with no patched release. It enters via
  `serde_yaml`; changing to `serde_yaml_ng` alone retains that dependency.
  YAML parsing/emission spans 16 Rust source files, including mapping order,
  aliases/merge keys, and size/depth defenses. A compatible migration needs a
  separate reviewed slice. This round adds no advisory ignore, disables no
  check, and does **not** satisfy the dependency/merge gate.
- Eight normal Rust ignores remain: seven external Mihomo/sing-box/Xray
  validator cases and one real-process soak. They were not run separately.
  Installer/updater isolation, Docker/ARM64, native VM, remote CI and live proxy
  connectivity were not rerun for this slice. The matrix's 153 historical pass
  and 4 not-run states are not claims of fresh execution.

## Reviewed frontend, backend and YAML follow-up (2026-10-13)

This authorized follow-up retains the five commits from the preceding bounded
round on `fix/bounded-quality-2026-10-13`. Starting and rechecked remote `main`
remain `0afc5c15d6f0b724c8799f712fde4841e1972b6c`. The passing dependency gate
below supersedes the preceding checkpoint's unresolved YAML advisory; the old
record remains historical evidence, not the current dependency status.

Confirmed existing defects and resulting behavior:

- 2FA enable/disable/recovery-code changes now compare the stored enrollment
  generation and commit user state, secret state and recovery codes together.
  Ten deterministic interleaving/rollback tests cover stale setup, duplicate
  enable, stale disable/regeneration and owner mismatch. DTOs and schema are
  unchanged.
- Auto JSON imports select the outbound schema by structural keys. Unsupported
  Xray entries no longer make a successful sing-box parse mask the real format.
  Parse failures and persisted outcomes retain original input order; handler
  logs do not echo raw parser diagnostics. OpenAPI is regenerated from code.
- Dashboard sections distinguish loading, failure and empty success and retry
  independently. Dates, IEC units and a text alternative explain the existing
  traffic data. Subscription actions expose consequences before destructive
  requests, maintain pending/completion focus, and keep primary actions visible.
  Virtual node rows retain keyboard scrolling and row-count/index semantics.
- The lockfile retains `quinn-proto` 0.11.18 and removes `serde_yaml` and
  `unsafe-libyaml`. No advisory ignore or other policy exemption was added.

YAML migration scope and maintenance cost:

The new technical leaf crate contains 1,582 source lines in nine modules.
It uses `granit-parser` 1.3.0 for syntax events and `serde-saphyr` 1.3.0 with
only its serialization feature. It does not copy a lexer or enable includes,
environment interpolation or source-snippet errors. The owned compatibility
surface is ordered Value/Number/Serde semantics, legacy scalar resolution,
pre-expansion alias cost/depth checks, separate source JSON projection and
complete generated-document validation. Those contracts carry continuing
maintenance cost; passing test counts alone do not establish compatibility.

Independent probes compared old bounded parsing, old source JSON projection
and old `serde_yaml::from_value` with their corresponding new entry points.
The corpus covers scalar/tag/range boundaries, duplicate and complex keys,
merge ordering, anchor rebinding, resource limits, collection/enum conversion,
serialization and complete publication output. It explicitly preserves raw
source keys, last-key-wins source objects, ordinary source `<<`, and ordered
template merge behavior. Both reviewers found the concentrated boundary
justified; no consumer duplicates its compatibility policy.

Known compatibility differences are deliberate and documented in M5 and the
template feature guide: ambiguous compact flow `?` entries fail with guidance
to separate the indicator or quote literal text; Tab-only `{?\t}` and some
unindented quoted continuations remain parser limitations. A bare `?` at end
of input is also rejected. Literal NEL/LS/PS are rejected even inside comments,
where changing line termination could swallow a following key. Double-quoted
Unicode escapes preserve the intended characters. Historical serialized LS/PS
text may need editing and resaving with escapes. Nonstandard URI tags that the
old loader ignored are now rejected under the existing no-custom-tags contract.
Omitted keys follow YAML 1.2 and rebound anchors use the latest definition,
correcting a previous loader result. Normal quoted text, comments, URLs and
password strings containing question marks or Tabs have positive regressions.

Review and final-tree evidence:

Two independent lanes reviewed the actual final diff in each of two rounds.
R1 found Unicode line-break reinterpretation, including comment termination;
the shared input guard and cross-entry regressions closed it. R2 found a
connected omission in the hand-written Mihomo string emitter; escaping LS/PS
closed native/V3 publication and exact-string round trips. Independent API
probes verified that deep generated duplicate keys preserve last-good output
for both template types. Final screenshot inspection then found the hidden
table's intrinsic height adding blank page scroll. Its wrapper fix failed the
new assertion on both old desktop/mobile builds and passed on both new builds;
an independent Chromium accessibility-tree check retained the table and all
30 rows. All accepted code findings are closed.

The final reviewed implementation manifest covers 111 paths, SHA-256
`38986a88179f92d256c606e07c2a503caf14a6c4eb5310c43916d0a1d450554b`.
This appended evidence record is documentation-only and is checked separately.

| Final local gate | Actual result |
| --- | --- |
| `cargo fmt --all -- --check` | pass |
| `cargo clippy --locked --offline --all-targets --all-features -- -D warnings` | pass |
| `cargo test --locked --offline --all-targets --all-features` | 1,192 passed, 0 failed, 8 ignored; 109 suites |
| `cargo test --locked --offline --all-features --doc` | 15 suites passed; zero runnable examples |
| Seven ignored Mihomo/sing-box/Xray validator tests, run explicitly | 7/7 passed with repository-pinned, checksum-verified clients |
| Production backend/Web builds, WASM check, CSS regeneration | pass; generated CSS unchanged on regeneration |
| Generated OpenAPI comparison | byte-for-byte match |
| Playwright legacy / functional / lifecycle | 16/16, 103/103, 3/3; zero skips, retries or flaky results |
| Functional project coverage | API 15, desktop 44, mobile 44 |
| Release process soak, 90 seconds with required telemetry | pass: 2,870 cycles, 13,625 requests, zero unexpected failures/error logs |
| Docs and acceptance bindings | 157 cases, 564 symbol references; all checks pass |
| Architecture and CI inventory | 17 packages, 9 Rust shards, 4 browser lanes; pass |
| Architecture / CI Python / soak-unit / health-deadline tests | 10/10, 15/15, 1/1, 2/2 |
| `cargo deny --locked check` | advisories, bans, licenses and sources all pass |

The release binary SHA-256 is
`90d1f9044d2366498bf6356b710813b165614bf3885b2a9a7acba20b0c8c6a23`;
the final Web file-manifest SHA-256 is
`bd25ec31c07e5df99cdda565167b25a3045ca7ec71d0a64b6630fa45580b99c4`.
Browser execution checks both identities before and after the suite. Real
clients are Mihomo 1.19.0, sing-box 1.13.14 and Xray 26.3.27. Their config checks
do not establish live proxy connectivity. The short soak checks the existing
bounded envelopes and is not a performance improvement or long-term leak claim.

Environment boundaries and non-pass states at this local checkpoint:

- An initial complete Rust build exhausted the 32 GiB workspace volume. Only
  rebuildable incremental output was removed; source and evidence were kept.
  Final Rust gates use `CARGO_INCREMENTAL=0`, `CARGO_PROFILE_DEV_DEBUG=0` and
  `CARGO_PROFILE_TEST_DEBUG=0`; no tests or assertions were disabled.
- The first real Mihomo check failed before config parsing because its default
  config directory was read-only. All seven checks subsequently passed with
  `XDG_CONFIG_HOME` pointing to a temporary writable directory; no fixture or
  assertion changed.
- Official browser installation remains blocked by the previously recorded
  redirect-domain restriction. Actual final evidence uses system Chromium
  154.0.8037.57 and Playwright 1.62.1. Bundled Chromium 151, other engines and
  real screen-reader software were not tested; no new domain was authorized.
- Isolated installer smoke could not start under the default sandbox because
  bubblewrap's UID mapping is read-only (zero test bodies ran). This is a local
  environment blocker, not a passing check. Docker client and daemon read-only
  queries return 28.4.0, but Docker acceptance checks were not run locally and
  remain for the authorized work-branch CI. Native VM/systemd, signed-update
  deployment, ARM64 runtime and long soak were not run locally for this follow-up.
- The workflow additionally accepts only this exact work branch for push
  events so an authorized branch push can run its existing complete baseline.
  Permissions, required jobs and release triggers are unchanged. Remote branch
  SHA and terminal CI evidence, if authorized and available, belong in the
  external handoff; this local record does not assert remote CI completion.

The final tracked and untracked change set passed a redacted, context-reviewed
sensitive-information scan. Screenshots use disposable synthetic fixtures;
no database, master key, storageState, real credential or production state is
part of the patch. The matrix's historical 153 pass / 4 not-run statuses still
do not claim every registered case was freshly executed.

### 2026-10-13 — bounded ownership and node-list follow-up

This follow-up starts at `56e81b8fc8d6694962080a03cead98e824050c10`
on its own work branch. It changes only Auto JSON dispatch, existing cache/node
ownership, and node-page derived projections. Two design counter-review rounds
preceded implementation; two actual-diff review rounds found no unresolved
product blocker. R1 strengthened the existing cache activation/preview test and
completed acceptance bindings. R2 corrected an external RSS summary label and
retained adverse measurements rather than treating them as successful budgets.

The new immediate-filter/select regression fails on the frozen old UI in both
desktop and mobile: filtering to one node and selecting in the same event task
sends the previous 50 IDs. The current UI sends the current single ID. Its other
regressions cover list replacement, content changes with identical projected
indices, empty-source subscriptions, all filter inputs, category clearing,
pagination errors and loaded matches beyond the visible window. The previous
design and server-owned state boundaries remain in place.

| Final local gate | Actual follow-up result |
| --- | --- |
| Format, locked all-target check and Clippy with warnings denied | pass |
| Locked all-target/all-feature Rust tests | 1,202 passed, 0 failed, 8 ignored; 110 suites; 21 Criterion test-mode checks |
| Doc tests | 15 suites passed; zero runnable examples |
| Explicit ignored Mihomo/sing-box/Xray validators | 7/7 passed with the previously pinned clients |
| Production backend/Web builds and WASM check | pass; final production source/artifact identities unchanged through runtime checks |
| CSS regeneration and generated OpenAPI | unchanged; byte-for-byte OpenAPI match |
| Playwright functional / legacy / lifecycle | 111/111, 16/16, 3/3; no skips, retries or flaky results |
| Functional project coverage | API 15, desktop 48, mobile 48 |
| Release process soak, 90 seconds with required telemetry | 3,114 cycles, 14,766 requests, zero unexpected failures/error logs |
| Docs / architecture / inventory | 157 cases, 580 symbol references; 17 packages, 9 Rust shards, 4 browser lanes; pass |
| Architecture / CI Python / soak-unit / health-deadline tests | 10/10, 15/15, 1/1, 2/2 |
| `cargo deny --locked check` | advisories, bans, licenses and sources pass; the same 11 tool workspace-span diagnostics remain |

The frozen release binary SHA-256 is
`58b36aad8450bdff0db5355b30a4c27645a27cc25516cef0eacd9190d3bf85a0`.
No dependency or security exception changes are made in this follow-up.
The exact work branch is added to the existing CI push filter; permissions,
required jobs and release triggers are unchanged. Remote SHA and terminal CI
proof, when available, are separate handoff evidence; this local checkpoint
does not assert their completion.

Performance evidence is bounded and descriptive. Three interleaved native
rounds retain 288 process runs and 9,360 sample records, with uninstrumented
latency separate from allocator instrumentation. All 120 complete normalized
JSON outcomes agree. At 10k entries, Auto sing-box/Xray parse-plus-drop P50 is
27.00/49.25 to 17.63/31.61 ms; cached generation is 2.163 to 1.571 ms, with
cumulative Rust allocation traffic 3,455,273 to 1,181,732 bytes. These are not
whole-request, live-heap or overall-memory claims.

Costs remain explicit: 10k Auto Xray RSS after 40 operations and result drops
rises from about 54.7 to 61.6 MB; at 1k it rises about 3.45 MB. Native 10k
uncached pooled P50 rises 4.40%, and 1k cached rises 4.65%. Three HTTP AB/BA/AB
pairs (312 timed samples, 552 requests, 48 clean server lifecycles) preserve
same-input/output checks but do not cancel those observations: 1k uncached
pooled P50 rises 18.79%, and 10k duplicate import rises 13.51%, with mixed
per-round directions and variable unchanged controls. Stable cross-entry
uncached or complete-import acceleration is not established; a real regression
is not excluded. Ownership changes are retained for their narrow, reviewed
removal of copies, with no extra query, cache or transaction policy changes.

UI-only ABBA runs pass 16/16 and verify all 112 replayed response bodies. For
10k desktop small-step scrolling, Script/Task duration is 632.98/701.83 to
42.15/121.79 ms per fixed sequence; rAF p95 stays about 16.8 ms. Small searches
can be slower by 0.05–0.60 ms, and 10k desktop post-GC renderer RSS is about
0.53–0.80 MiB higher. This is not an FPS, physical-phone, API-load or overall
memory improvement claim. Renderer RSS, JS heap and WASM capacity stay separate.

Raw native counters also contain 332 non-monotonic reported VmHWM transitions
across 113 of 288 runs, including both variants and controls. The largest is
663,552 bytes; the cause remains unexplained. The handoff retains these counters
and the audit script, but does not infer precise peak live memory from them.
RSS after warmup, after samples and after pool/runtime close are separately
labeled. No long-term leak or statistical-significance claim is made.

All three measurement lanes use serial isolated windows and synthetic data;
no sample is silently rerun or removed. A transient executor transport loss did
not restart the native comparison process. The original incomplete seed-export
pilot remains excluded with its harness correction documented. Local browser
evidence uses system Chromium 154; the previously blocked official-download
redirect was not newly authorized. Other browser engines, real assistive
technology, physical mobile hardware, installer/Docker acceptance, native VM,
signed deployment and long-duration soak were not run locally for this follow-up.
The historical PERF budget rows remain not-run; these measurements do not
promote them to pass or justify broader rewrites.

### 2026-10-14 — bounded regression convergence

This round starts at `57a7714e2be9f862f9d000418cc356cac3d7cf32` on a separate
work branch. Production backend code remains at that revision after rejecting
an experimental owned-Xray document implementation. Three independent public
parser regressions remain: ordered mixed entries and raw/TLS fidelity, complete
document/shape validation, and the exact 10,000-entry boundary with error
precedence. The acceptance matrix binds these to PARSE-007/008 and SEC-005.

The shared browser navigation helper now waits for responsive CSS before
deciding whether to open the mobile menu. An unstyled aside is visible before
Dioxus inserts its stylesheet. A source/artifact-bound controlled reproduction
makes the old helper fail at the hidden navigation item, while the fixed helper
creates a subscription (201) and retrieves it (200). This agrees with the old
main scheduled CI log, but the unavailable remote trace prevents a definitive
claim about that historical run's sole cause. No retry, action-timeout relaxation
or forced hidden-element click was added.

| Final local gate | Actual result |
| --- | --- |
| Format, locked/offline workspace all-target/all-feature check and Clippy | pass; warnings denied |
| Full Rust tests with the same workspace/target/feature selection | 1,205 passed, 0 failed, 8 ignored; 111 suites; 21 Criterion test-mode checks |
| Doc tests | 15 suites passed; zero runnable examples |
| Explicit ignored native client-validator tests | 7/7 passed with pinned, checksum-verified tools |
| CI Python / soak-unit / health-deadline / architecture tests | 15/15, 1/1, 2/2, 10/10 |
| Docs / architecture / inventory | 157 cases, 582 symbol references; 17 packages, 9 Rust shards, 4 browser lanes; pass |
| CSS regeneration / production Web / generated OpenAPI | unchanged CSS, successful Web build, byte-identical OpenAPI |
| Playwright functional / legacy / lifecycle | 111/111, 16/16, 3/3; no skipped, retried or flaky tests |
| Telemetry-required release soak, 90 seconds | 3,161 cycles, 14,972 requests, zero unexpected failures/error logs |
| `cargo deny --locked check` | advisories, bans, licenses and sources pass; no new exception |

The eight ignored Rust cases remain reported as ignored in that command. Seven
validators ran separately; the Python-driven real-process soak above does not
claim that the ignored Rust soak wrapper ran. An initial compile ran out of
disk, and later helpers unable to open logs did not execute their commands.
The full Rust recovery used a separate temporary target, disabled debug symbols
and incremental output, and preserved assertions/features. An initial Mihomo
attempt failed at its read-only default config directory; the identical seven
tests passed with a temporary writable `XDG_CONFIG_HOME`. Both failed attempts
remain in the handoff rather than being overwritten.

The retained release binary SHA-256 remains
`58b36aad8450bdff0db5355b30a4c27645a27cc25516cef0eacd9190d3bf85a0`.
Final Rust gates bind tracked and untracked source before/after execution;
runtime gates separately bind the selected binary, compiled source and 21 Web
files. This appended documentation is checked afterward. Two independent
actual-diff review rounds and their validation closures have no unresolved
accepted product finding. Only the exact work branch is added to the existing
push allowlist; terminal remote CI is separate evidence, not asserted here.

New serial measurements retain 92 initial parser processes, 100 candidate
parser processes, 220 native-generation processes and 128 HTTP server processes.
The owned-Xray candidate regresses 1k parse/drop latency by about 15.8% versus
the starting implementation and does not reduce its 10k current RSS, so it is
excluded from the final code. The retained single-parse path is faster than the
quality baseline but still has about 13.25% higher 10k current RSS; lower
cumulative allocation traffic does not resolve that cost.

Selected-node moves are retained for an approximately 11.8 MiB paired reduction
in warmed 10k uncached resident memory versus their isolated reversion. This is
not a lower subsequent growth rate or an established latency improvement.
Cached ownership reduces allocation traffic, but cache-path resident costs and
unchanged list-control drift remain visible. The HTTP experiment uses eight
balanced pairs for each size/case, 1,280 timed requests and 384 warmups; it does
not establish uncached equivalence or stable acceleration. Its 10k cached-200
final RSS medians rise from about 28.7 to 37.0 MiB despite faster responses.
All raw values, AB/BA splits, intervals and rejected candidates are retained.

Current RSS/PSS/anonymous memory, requested-live bytes and raw VmHWM remain
distinct. Non-monotonic VmHWM observations are unexplained; no exact physical
peak, leak-freedom, overall-memory or production-throughput claim follows.
Performance budgets are not promoted to pass. Local browser evidence uses
system Chromium 154; no extra download domain was authorized. This round did
not locally run installer, Docker, ARM64, physical mobile, other browser engines,
real assistive technology, deployment or long-duration soak acceptance.

### 2026-10-15 — bounded rustls security update

This local round starts at `f1e54a2b3ad797a3fbac268cad1248f04592c6c3` on
`fix/rustls-security-2026-10-15`. Only rustls changes in the dependency graph:
the workspace minimum and locked version rise from 0.23.45 to 0.23.46 for
RUSTSEC-2026-0346 through 0349. Features remain `ring`, `std` and `tls12`.
The previous Quinn 0.11.18 protocol dependency and YAML migration are retained.
`deny.toml` and its existing paste exception are unchanged; no new exception,
security-check suppression, production-code change or CI trigger is added.

The four advisories match the old package version. No custom session-value
logging or ECH configuration was found, and rustls certificate Brotli is not
enabled (reqwest HTTP Brotli is separate). Ring offers classical groups only,
so the advisory's post-quantum downgrade is not established for this binary.
The underlying premature session-hint write is reproducible: two identical
public-API tests fail on 0.23.45 at the unauthenticated-hint assertions and pass
on 0.23.46. They cover an isolated ServerHello, a rejected certificate, and a
successful authenticated handshake as the positive cache control. An initial
tiny-cache fixture was confounded by a separate upstream eviction bug; review
corrected it to the default capacity of 256 before the final differential run.
The NODE-015 bindings supplement existing real-proxy/runner tests; these new
tests themselves use in-memory TLS and do not demonstrate a production exploit.

| Final local gate | Actual result |
| --- | --- |
| Format, locked/offline workspace all-target/all-feature check and Clippy | pass; warnings denied |
| Full Rust baseline | 1,207 passed, 0 failed, 8 ignored; 112 suites; 21 Criterion test-mode checks |
| Doc tests | 15 suites passed; zero runnable examples |
| Explicit ignored client validators | 7/7 passed with checksum-pinned tools |
| Docs / architecture / inventory | 157 cases, 584 proof references; 17 packages, 9 Rust shards, 4 browser lanes; pass |
| Architecture / CI Python / soak-unit / health-deadline tests | 10/10, 15/15, 1/1, 2/2 |
| Production backend/Web, CSS and OpenAPI | builds pass; regenerated CSS and OpenAPI unchanged |
| Functional / legacy / lifecycle browser checks | 111/111, 16/16, 3/3; no failures, skips, retries or flaky results |
| Telemetry-required release soak, 90 seconds | 3,179 cycles, 15,030 requests, zero unexpected failures/error logs |
| Fresh `cargo deny --locked check` | advisories, bans, licenses and sources pass; pre-existing policy warnings remain |

The advisory database is `edb58f5974b83eb8302332821cb6d389777aa351`, checked
on 2026-10-15. The release binary SHA-256 is
`949e713c2f5ac73dcef903db2252fde711170903687992e27fa672f0bb926a44`.
Source hashes and runtime artifact hashes are stable across their respective
gates. Native checks use a temporary target with debug symbols and incremental
output disabled; assertions and feature selection are unchanged.

Installer smoke is **blocked** before any test body: bubblewrap cannot set up
its UID map on the read-only environment (zero tests, setup error). Docker and
ARM64 image builds/runtime, bundled Chromium, other browser engines, physical
mobile hardware, native VM/systemd, signed deployment and long soak are
**not-run**. Browser evidence uses existing system Chromium 154. No remote CI,
push, PR, merge or deployment is performed in this round. The separate Python
soak does not claim that the ignored Rust soak wrapper ran, and short-run
success is not a performance improvement or long-term reliability claim.

### 2026-10-16 — approved template and protocol acceptance follow-up

This slice starts at main `aa6ecea37cb47e0ccecc204122aede45013a30e8` on
`test/subscription-protocol-acceptance`. It completes the separately approved
product corrections exposed by the initial test-only commit. The sanitized
attachment retains its full DNS/group shape and 23 representative ordered rules.
Structural placeholders now expand under fixed/dynamic selection, with explicit
empty-provider warnings and safe empty groups. Raw history and DNS ordering are
preserved. WireGuard endpoints, Snell version/security constraints, V2Ray Reality
rejection and complete ShadowTLS URI rejection match the documented matrix.
Generation cache v5 invalidates prior output semantics.

Two independent review lanes found and closed endpoint collapse, security-field
loss, target restrictions, default routing, wrapper tag collisions, cache-notice
fallback and placeholder isolation issues. Regression tests cover each accepted
finding. The compatibility tests were extracted from their source module to stay
within the existing file-size fuse; its former exception was removed.

| Local gate | Actual result |
|---|---|
| `cargo fmt --all -- --check` | pass |
| `cargo clippy --locked --all-targets --all-features -- -D warnings` | pass after two equivalent conditional-style fixes |
| `cargo check --locked --all-targets --all-features` | pass |
| `cargo test --locked --all-targets --all-features` | 1,229 passed, 0 failed, 10 ignored; 114 result groups; 21 benchmark smoke checks |
| `cargo test --locked --all-features --doc` | pass; no runnable doctests |
| Focused subscription acceptance | 10 passed, 2 explicit validator ignores |
| Explicit server core validators | 2 passed: 31 individual delivered configurations, 3 mixed sets, 1 full DNS routing template, plus invalid-protocol controls |
| Existing emitter core validators | 7/7 passed |
| Architecture / docs / inventory | 17 crates; 157 acceptance cases, 601 symbol references; 9 Rust shards and 4 browser lanes; pass |
| Architecture / CI Python / soak-unit / health-deadline unit tests | 10/10, 15/15, 1/1, 2/2 |
| Generated OpenAPI comparison / `git diff --check` | pass; OpenAPI unchanged |

Core versions are checksum-pinned Mihomo 1.19.30, sing-box 1.14.3 and Xray
26.3.27. Ordinary deterministic tests perform no core downloads. Both native
HTTP source refresh and public subscription download run on loopback; core
validation uses isolated temporary directories, synthetic geosite data and
bounded subprocesses. No real proxy endpoint, template resolver or production
service was contacted. This does not establish live proxy connectivity,
production DNS behavior or performance improvements.

The ten ordinary ignores comprise the nine separately executed core-validator
tests and the real-process soak wrapper. Browser/WASM, release artifacts,
Docker/ARM64, supply-chain policy and the real-process soak were not run locally
for this slice; their hosted results must be checked on the exact final PR head,
not inherited from the earlier test-only SHA. PR workflows intentionally skip
multiarch. No merge or deployment is authorized.

### 2026-12-05 — CP10 deployment follow-up

The release baseline was `c49e87dacba634f4c2622549ab757b70cc63cfaf`
(`main` and `v0.1.5`). The candidate binary, Web assets and Docker images
used here were built from `c39f4072c908019db190f8126397bb8ed10af1a6`.
The follow-up commits cover test behavior and acceptance evidence.

| Check | Observed result |
| --- | --- |
| Linux installer harness | 14/14 with the verified candidate binary and Web assets in bubblewrap. The host was ARM64 with amd64 userspace emulation. |
| Installer on real systemd (DEPLOY-002) | 9/9 in a disposable Debian 13.8 amd64 QEMU guest with systemd 257 as PID 1. The signed v0.1.4 binary passed initial install and reboot. The candidate migrated schema 0028 to 0031 and started with its matching Web assets. Failed-start rollback, retained recovery material, and SIGKILL recovery passed. |
| Native Linux amd64 image (DEPLOY-003/005) | The original Dockerfile built and ran on a GitHub Linux x86_64 runner with its native Docker daemon. The image became healthy in 5.252 seconds. Root Web, live and ready returned HTTP 200. The runtime UID was 1000. Six initialization cases and bounded log rotation passed. [Native runner evidence](https://github.com/Develata/deve-sub/actions/runs/47380919116) |
| Compose browser | 1/1 with locked Chromium 151.0.7922.34 against the source-built ARM64 image. Fresh setup, five formats, four client validators, and identical delivered bytes across a restart with the same named volume passed. Two mismatch runs rejected the wrong project and origin before browser setup or restart. |

The VM case uses `native_vm.py --schema-upgrade 28 31` with the two exact
binaries and candidate Web assets. Assets are served from guest-local download
fixtures with per-version Web markers. The test stops the old service and
saves the database and key before running the explicit migration. The
rollback cases exercise the binary, frontend and unit files. The Compose case
records the observed image ID, binary and Web index hashes, and the named
volume. It exercises a restart of the same container. The native runner used
the temporary `fix/cp10-native-acceptance-20261205` branch.

The macOS Rust baseline returned 1,327 passed, 10 ignored and 21 Criterion
smoke checks. Strict Clippy, formatting, doc tests, docs, architecture and CI
inventory passed. The changed CLI tests passed on Linux arm64 (9/9) and the
macOS updater suite passed (4/4). The transport smoke exercises 500 complete
responses with at most 64 in flight.
