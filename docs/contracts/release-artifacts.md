# Release Artifacts

## Scope and authority

This contract defines the M8 native distribution and updater boundary. Product
behavior is owned by `plan/milestones/M8-deployment-and-hardening.md`; CI artifact
identity is owned by `ci-evidence.md`.

## Version and assets

A release tag is `v` followed by the workspace Cargo SemVer. A SemVer
prerelease is explicitly marked as a GitHub prerelease and cannot become
the stable latest release. Stable and prerelease versions must omit SemVer
build metadata (`+...`), which is invalid in OCI tags; tag runs and manual
preflight both reject it before building or publishing distribution artifacts.
One release contains:

- `deve-sub-linux-amd64` and `deve-sub-linux-arm64`: executable native binaries.
- `deve-sub-web.tar.gz`: the same invocation's verified frontend, with
  `index.html` and nonempty JavaScript, WASM and CSS under `assets/`. The archive
  contains only relative regular files/directories, without parent traversal.
- `checksums.txt`: SHA-256 entries for both binaries and the frontend archive.
- `deve-sub-manifest.json` and `.json.sig`: manifest bytes and their raw 64-byte
  Ed25519 signature. The manifest has `version`, `target` and `assets`; each asset
  has `name`, `sha256`, and `size`. Asset names identify the native architecture;
  the legacy top-level `target` describes the primary binary, not every asset.
- `deve-sub-sbom.json` and `deve-sub-web-sbom.json`: CycloneDX inventories
  for the native CLI and frontend-enabled WASM binary, respectively.

Manual `workflow_dispatch` requires ci-non-browser and a separate full
acceptance-gate that verifies operator-approved same-clean-commit local browser
evidence before either distribution build. The release environment receives the approved
bundle privately and checks the manifest against the separately supplied digest
as specified in [CI evidence](ci-evidence.md#local-browser-bundle). Missing or
stale input blocks both manual and tag runs. After both gates pass it runs both native build/smoke jobs and
artifact assembly, including signature and SBOM generation, without creating
a tag, Release or image publication. Successful manual runs retain exactly the
eight distribution assets listed above as the `release-candidate` Actions
artifact for seven days, after checking every asset is nonempty. This explicit
allowlist excludes signing secrets and intermediate files. Download this
artifact for signed updater acceptance; it is not a stable release channel.
Tag pushes repeat those gates before publication.

The GitHub Release body comes from the reviewed
`docs/guides/release-v<workspace-version>.md` in the release commit, without
automatically generated or appended notes. Missing, empty or version-mismatched
notes stop assembly. Links in that body use absolute HTTPS URLs so they also
work on the Release page; repository documentation links pin the release tag.

Docker publishes the same version as a lowercase GHCR reference containing
both `linux/amd64` and `linux/arm64`: `ghcr.io/develata/deve-sub:<release-tag>`
(for example, `ghcr.io/develata/deve-sub:v0.1.1`). The optional
`ghcr.io/develata/deve-sub:latest` alias points to the same multi-platform
digest as the current stable GitHub release. After publishing the versioned
image, the serialized Docker release job checks that its tag is stable
(`vMAJOR.MINOR.PATCH`) and still matches GitHub's `/releases/latest`; only then
does it promote the digest. Prereleases, old-release reruns, and manual
preflight builds do not move `latest`. Promotion failure fails the job while
leaving the versioned image available; rerunning the job retries promotion.

The default Compose deployment consumes an explicit release tag and
requires no local build; its named volume persists the database and master key
across container replacements. `DEVE_SUB_IMAGE_TAG=latest` explicitly selects
the moving alias; pulling it may select a newer version and does not itself
replace a running container. Operators still back up before `up -d`.

## Installation and update

### Container administrator bootstrap

The container entrypoint accepts two optional environment variables:
`DEVE_SUB_ADMIN_USERNAME` and `DEVE_SUB_ADMIN_PASSWORD`. Both absent/empty leave
the Web setup wizard available. If either is nonempty, it invokes
`deve-sub user init-admin --if-needed --username ... --password-env
DEVE_SUB_ADMIN_PASSWORD` against the migrated database before starting HTTP.
The password is not passed on argv, logged, or stored in application config;
both variables are unset before executing the long-running server.

`--if-needed` queries existing users before resolving a password source. If
any user exists, it succeeds without creating, modifying or re-enabling users.
Otherwise normal setup validation applies: nonempty username up to 64 bytes,
password from 8 through 1024 bytes, and Argon2id hashing. A missing/invalid
source aborts startup instead of silently exposing Web setup. Non-UTF-8
environment values are rejected without including their contents in errors.
The atomic repository operation decides concurrent winners; an already
initialized result is a no-op only with this flag. Without it, the manual CLI
keeps rejecting repeated initialization. No database migration is added.

### Native installation and updates

The installer resolves a release tag once, verifies both downloaded payloads,
installs the binary and frontend, and passes the absolute frontend directory to
systemd. Success requires readiness plus the expected running version.
Readiness probes use the configured listener address (wildcards map to the
corresponding loopback), bypass environment proxies, and use the saved unit
address when verifying recovery. Upgrading an active service requires an
installer-managed unit with an explicit `--bind` argument. An
installation failure stops the new process, restores the previous binary,
frontend and unit, and restarts a previously active service. Failed recovery
retains the backups for operator repair. The installer
bootstraps trust through HTTPS; its checksum is integrity evidence only.

`deve-sub update` requires valid signed assets by default. When **both** signed
assets are absent, `--allow-unsigned` permits a manually trusted development
source's `checksums.txt`; a missing flag, partial signature, invalid signature,
version mismatch, hash mismatch or size mismatch aborts before swapping the
binary. `--force` permits a same-version reinstall; downgrades require the separate
`--allow-downgrade` operator override. Neither bypasses authentication.
The updater replaces the binary only. With `server.serve_web=true` (the default),
it refuses before fetching or writing unless `--binary-only` explicitly accepts
version skew. An unreadable/invalid explicit config is an error. Use the installer
to update native Web assets or update the complete Docker image. No atomic
binary-plus-Web self-update or database rollback is claimed.

## Failure and verification

The workflow checks the signing secret against the embedded production public
key before signing. No private seed appears in source, fixtures, arguments or
logs. Missing keys, bad artifacts or failed gates cannot publish a release.

UPDATE-001/002 cover updater behavior; DEPLOY-002 covers native installation.
An isolated installer smoke verifies staging, assets and rollback but does not
replace actual systemd deployment evidence. Historical `not-run` cases remain
non-pass until that path is executed.
