# Deve Sub v0.1.5 release notes

Changes since v0.1.4, with compatibility and upgrade guidance.

## Changes

- Update security dependencies carried on the main branch since v0.1.4, including
  the zstd and TLS stacks and SQLx. Update the Ed25519 verifier to
  `ed25519-dalek` 3.0.0 and `curve25519-dalek` 5.1.0. The production public key,
  manifest schema and raw signature format are preserved. Update the locked
  `cookie` and `rustix` packages to patched versions and replace the withdrawn
  `pin-project-lite` version.
- Fix mobile navigation on short screens and across the desktop breakpoint.
  The drawer keeps logout reachable and restores keyboard navigation and focus
  when it closes.
- End source, node, template and subscription pagination at a full final page.
  Keep the current subscription list and busy state isolated from superseded
  requests. List-read retries preserve successful edits, and keyboard focus
  remains usable throughout the refresh.
- Load every template option in the new subscription form. The form reports
  loading and retryable failures and keeps unrelated draft fields during retry.
- Cancel in-flight probe measurements when a probe run is cancelled.
- Run strict Clippy on the actual Wasm frontend target. Improve isolated
  browser test setup, failed server startup cleanup and concurrent teardown.

## Upgrade

Back up the database and master key first. There are no schema migration
changes since v0.1.4. Native Web deployments should install the binary and Web
archive from the same release. The signed binary updater retains its existing
binary-only scope. See the [updater and artifact contract](https://github.com/Develata/deve-sub/blob/v0.1.5/docs/contracts/release-artifacts.md).

For Docker deployments, set `DEVE_SUB_IMAGE_TAG=v0.1.5` in the existing Compose
project and recreate the service with the same persistent volume. The
versioned image supports Linux amd64 and arm64.

## Verification

The release workflow runs the full CI baseline, builds and smoke-tests both
native targets, and assembles the paired Web archive, SHA-256 checksums,
Ed25519 manifest and SBOMs. The manual preflight checks the same release
commit without publishing. Publication and dual-architecture GHCR promotion
occur in the tag run.

[Full comparison](https://github.com/Develata/deve-sub/compare/v0.1.4...v0.1.5)
