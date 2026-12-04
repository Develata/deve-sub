# Deploying and Updating Deve Sub

The [current stable release](https://github.com/Develata/deve-sub/releases/latest) provides
Linux amd64/arm64 binaries, matching Web assets and a multi-platform Docker
image. Pin the release version for repeatable deployment.
See the [M8 blueprint](../plan/milestones/M8-deployment-and-hardening.md) and
[artifact contract](../contracts/release-artifacts.md) for the authoritative
behavior and file formats.

The native installer installs both the binary and Web UI, configures systemd,
and waits for readiness. Rerun the installer to update the complete native
installation. Existing databases are not automatically migrated during native
upgrade: back up first and explicitly migrate when a new release requires a
schema change. Failed or interrupted installation retains a recovery checkpoint
at `/var/tmp/deve-sub-install.pending`; inspect its private backup directory and
restore the previous unit/binary/Web before clearing it. An old process must
pass readiness and version checks before automatic rollback removes backups.
Docker upgrades replace the complete versioned image.

Backup checks a snapshot's stored master-key binding before publishing its
archive. Restore checks that binding and the recorded migration history before
replacing the target database. Wrong required keys or inconsistent schema
metadata stop the operation and preserve the previous archive or database.
See the [backup and restore guide](../guides/backup-restore.md) for legacy
archive limits and separate master-key backup requirements.

Explicit migration now checks existing history, original-key binding and
supported legacy data before changing schema. It writes a private rollback
snapshot/key pair, upgrades a sibling staging copy and verifies it before
replacement. Populated pre-0015 sensitive tables and unbound encrypted/HMAC
state require separate reviewed recovery. Management commands initialize empty
databases but require explicit migration for existing older schemas.

Runtime rotation and audit retention/manual cleanup are documented in
[日志管理](logging.md). Compose bounds its own runtime logs; database audit history
defaults to 90 days in builds containing the M10 lifecycle extension (0 disables).

Subscription-source refresh and traffic-panel sync connect directly to the
addresses checked by their SSRF guard. They do not inherit `HTTP_PROXY`,
`HTTPS_PROXY` or `ALL_PROXY`; proxy-side DNS resolution would invalidate the
checked destination. Deployments must provide direct reachability to these
sources/panels. This does not change client proxy configurations generated for
subscribers, or explicitly configured real-proxy node tests.

`deve-sub update` replaces the native binary and checks a signed manifest by
default. With Web serving enabled (including default configuration), it refuses
before downloading unless `--binary-only` explicitly accepts frontend version
skew. `--force` allows same-version reinstall; downgrade requires
`--allow-downgrade`. None of these flags disables signature verification. The explicit
`--allow-unsigned` option is for manually trusted development release sources;
it accepts checksum-only metadata and does not authenticate the publisher.
It never bypasses a malformed, partial or invalid signature. Native Web assets
are not replaced by this command.

Acceptance: DEPLOY-001 through DEPLOY-005 and UPDATE-001/002. Check the acceptance
matrix for executed evidence; implemented deployment files alone do not prove
that every deployment platform has been exercised.

## Docker Compose

Optional administrator bootstrap: set `DEVE_SUB_ADMIN_USERNAME` and
`DEVE_SUB_ADMIN_PASSWORD` in the Compose directory's `.env`; the Compose file
passes them to the container. Use single quotes around passwords containing
`$` to prevent Compose interpolation. The entrypoint creates the first admin
before serving HTTP and removes both variables from the server's environment.
Use the configured credentials to log in directly. Keep `.env` private and
remove the bootstrap settings after creation if no longer needed.

Both variables unset/empty preserve Web setup. Partial/invalid credentials
prevent startup on an empty database. Any existing user makes initialization a
no-op, including changed credentials on container recreation; this cannot
reset passwords or re-enable disabled accounts. The shared application command
hashes the password with Argon2id and atomically permits only the first user.
The [artifact contract](../contracts/release-artifacts.md#container-administrator-bootstrap)
owns exact CLI and environment semantics. `v0.1.1` includes this feature;
the older `v0.1.0` image does not.

The [repository Compose file](../../docker-compose.yml) defaults to
`ghcr.io/develata/deve-sub:v0.1.6`, including the binary and Web UI. Save it in a
`deve-sub` directory and run `docker compose pull` followed by
`docker compose up -d` there. No source checkout or local build is required.
Compose selects `linux/amd64` or `linux/arm64` for the host. The image entrypoint
initializes the key on first boot, runs migrations and starts the server.

The named volume at `/app/data` contains both the database and master key.
Before upgrading, back up the database and separately save its matching master
key. Keep the same Compose project and volume. Select `DEVE_SUB_IMAGE_TAG=v0.1.6`
in the existing project's `.env`, pull the new image, and stop the old service.

A v0.1.5 database with nodes needs a reviewed security map before the new
service can start. Prepare it using the
[historical node review procedure](../guides/backup-restore.md#历史节点安全清单).
Place the reviewed map and any referenced evidence under a private directory
readable by the container user (UID 1000). Use container-visible paths for
evidence references. Run the preview against the original volume:

```sh
docker compose pull deve-sub
docker compose stop deve-sub
docker compose run --rm --no-deps --entrypoint /app/deve-sub \
  -v "$PWD/review:/review:ro" deve-sub migrate \
  --db-path /app/data/deve-sub.db --key-path /app/data/master.key \
  --security-map /review/security-map.json --preview
```

Review the reported node IDs, chains and cache impact. Apply the same command
with `--preview` removed after approval. For an existing v0.1.5 database with
zero nodes, use the same explicit migration with its database and key paths,
omitting the review mount, `--security-map` and `--preview`. After successful
migration, run `docker compose up -d --wait`. A fresh empty volume initializes
on first boot. To roll back a migrated deployment, restore the pre-upgrade
database and matching key together with the previous image.

To follow stable releases, set `DEVE_SUB_IMAGE_TAG=latest` in the Compose
directory's `.env`, then run `docker compose pull` and `docker compose up -d`.
The persisted setting applies to both commands; changing only the environment
of `pull` would leave a later `up` using the default version. Use a specific
tag in `.env` to pin again. `docker pull ghcr.io/develata/deve-sub:latest` also
works independently of Compose but does not replace running containers.
The alias advances only after the current stable release's versioned image
has been published; prereleases and old-release reruns do not advance it.
The `v0.1.1` release published the `latest` alias; both references pointed to
the same multi-platform digest when checked on 2026-09-23. A source push,
merge or manual preflight alone does not publish a new alias. Pin a specific published release unless following future stable releases is intentional.

For a source build, check out the desired release tag or an explicitly selected
branch/commit.
Replace the Compose service's `image: ...` line with `build: .`
(older tags may already use `build: .`), then run
`docker compose up -d --build`. This compiles Rust and Web assets locally and
requires the full checkout. Release-tag Compose files are immutable snapshots
and may retain an older default image tag. Set `DEVE_SUB_IMAGE_TAG` in a local
`.env` to pin the intended image, as shown in the
[README Docker instructions](../../README.md#quick-start).
