# Milestone 11 — Archive and Snapshot

## Scope

Full-state backup and restore: database snapshot, configuration export, and
CLI-driven restore. M11 delivers the `deve-sub backup` and `deve-sub restore`
CLI subcommands (reserved in AGENTS.md naming section), a snapshot format that
captures the complete application state (SQLite database + master key
reference + metadata), and a restore-verify path.

M11 is a **low-priority** milestone. It is scheduled after M9 and M10 but may
be deferred further if higher-priority work (M8 deployment hardening, client
compatibility validation OUT-001 through OUT-007) takes precedence.

## Dependency

M1 (Infrastructure) must be complete. The SQLite pool, migration framework,
and CLI infrastructure are prerequisites.

M6 (Subscription Distribution) must be complete. The backup must capture
subscriptions, templates, traffic records, and probe data — all of which land
by M6/M7.

M7 (Probes and Detection) must be complete. Probe sources, latency records,
and dashboard data are part of the application state.

M10 (Observability and Audit) should be complete. Audit logs and traffic
daily snapshots are part of the application state; backing them up is more
valuable after they exist.

## Vertical slice

```text
deve-sub backup --output /path/to/backup.tar
    → snapshots the SQLite database (VACUUM INTO or .backup)
    → exports configuration (server config, master key reference)
    → writes a versioned backup manifest
    → writes backup.tar

deve-sub restore --input /path/to/backup.tar
    → reads backup manifest, verifies version compatibility
    → stops the server (or refuses if server is running)
    → stages the snapshot and verifies archived row counts
    → runs forward migrations on the staging database
    → checks integrity, checkpoints and atomically replaces the target
```

## Deliverables

- Backup format: versioned tar archive containing:
  - `manifest.json` — backup version, schema version, timestamp, row counts
  - `database.sqlite` — snapshot of the SQLite database (VACUUM INTO)
  - `config.json` — non-secret configuration (server bind address, port, etc.)
  - `metadata.json` — backup metadata (Deve Sub version, git commit, host)
- CLI: `deve-sub backup --output <path>` (creates backup), `deve-sub restore
  --input <path>` (restores from backup).
- Restore verification: compare archived row counts before forward migrations;
  migrations may add derived rows. Check staged schema integrity afterwards,
  then checkpoint and atomically swap only a verified database.
- Migration handling: if the backup's schema version is older than the
  current binary's schema version, `restore` runs forward migrations after
  restoring the database. If the backup's schema is newer, `restore` refuses
  with an error (forward-only migration policy — constraint #13).
- Server lock: `restore` refuses while `serve` holds the sidecar flock, with
  a SQLite write-lock probe as an additional check. `backup` can run while the server is
  running (SQLite snapshot is consistent via `VACUUM INTO`).
- Documentation: backup/restore guide in `docs/guides/`.

## Slicing

M11 is delivered in two slices:

1. **Backup**: `deve-sub backup` CLI command, backup format, SQLite VACUUM
  INTO snapshot, manifest and metadata generation. Acceptance: BACKUP-001
  (backup creation), BACKUP-002 (backup contents verification).
2. **Restore**: `deve-sub restore` CLI command, backup parsing, database
  restore, forward migration handling, verification pass, server lock.
  Acceptance: BACKUP-003 (restore + verification), BACKUP-004 (forward
  migration on restore from older schema).

## Architecture

### Backup format

```text
backup.tar
├── manifest.json     # { "version": 1, "schema_version": 14, "created_at": "...", "row_counts": {...} }
├── database.sqlite   # VACUUM INTO snapshot (consistent, no locks held)
├── config.json       # non-secret server configuration
└── metadata.json     # { "deve_sub_version": "...", "git_commit": "...", "host": "...", "os": "..." }
```

The backup is a tar archive, not a directory, to ensure atomicity (single
file to copy, transfer, or upload). The manifest carries the schema version
so `restore` can decide whether to run migrations.

### SQLite snapshot

`VACUUM INTO '/path/to/snapshot.sqlite'` produces a consistent snapshot
without holding write locks on the main database. This allows `backup` to run
while the server is serving requests. The snapshot includes all tables,
indexes, and triggers.

The manifest's schema version and row counts must be read from this completed
snapshot through a read-only connection, never from the concurrently changing
live database. Check the snapshot's integrity before publishing the archive.
Concurrent writes or retention therefore cannot make a successful backup's
manifest disagree with its archived database.

If the completed snapshot contains a `key_metadata` binding, the loaded key
must match that binding before the archive is published. A bound snapshot
requires its original key even when no explicit key option was supplied.
The manifest fingerprint describes that checked key, not an unrelated key
chosen by the operator. Before publishing a backup, authenticate retained
encrypted generation cache entries with the loaded key. Verify foreign-key
integrity before publishing a backup or replacing a restore target. The
current archive records counts for node security review batches, states and
events. Backup verification never creates or changes a binding.

### Restore and migration

Explicit upgrade and archive restore share read-only history/key/legacy-data
preflight from plan/14. Management commands take the stable database lock before
connecting and cannot implicitly migrate existing schemas. Explicit upgrade
persists a private rollback snapshot and original key pair before forward
migration on staging; verify schema, payload authentication, key binding,
integrity, foreign keys and stable business row counts before replacement.
Known derived daily traffic backfill is verified against raw traffic instead
of incorrectly requiring an unchanged projection row count. Unknown unbound
encrypted/HMAC state is not authenticated by supplying an arbitrary key.

```text
restore(backup_path):
  1. require unique regular archive entries; check format/schema compatibility
  2. verify master-key fingerprint continuity; refuse a missing/wrong required key
  3. acquire the server sidecar lock; create a private, unique sibling staging
     directory and copy the snapshot into it, isolated from prior WAL/SHM files
  4. check the staged schema version against the manifest, and validate all
     applied migration checksums and success flags; an old schema must be a
     complete prefix of the embedded migrations
  5. verify the staged database key binding against the loaded key and manifest;
     compare archived row counts, then run forward migrations on staging
  6. require the current schema and key binding to verify after migration;
     verify PRAGMA integrity_check
  7. checkpoint, close, fsync and atomically replace the target with rollback protection
  8. report result; keep the existing target intact on pre-swap failure
```

An explicitly supplied restore key must load even if a legacy manifest omits
its fingerprint. Legacy snapshots without a database binding retain their
unverified status; fingerprint checks do not prove that every encrypted value
can decrypt. These checks neither bind a legacy database nor replace its key.
Preserving populated pre-envelope data during migration is a separate upgrade
requirement; schema validation alone does not establish that conversion.

## Failure/recovery

- An explicitly supplied `--key-path` (including `DEVE_SUB_KEY_PATH`) must
  load successfully before snapshot creation. A missing, unreadable or malformed
  key fails the backup without replacing an existing archive; it must never
  silently remove manifest fingerprint protection. Verify under BACKUP-001.
- Backup failure (disk full, permission denied): the partial backup file is
  deleted. The error is reported. The running server is unaffected.
- Restore failure (corrupt backup, wrong format): the existing database is
  not touched. The error is reported. The user must resolve the backup issue
  and retry.
- Restore with server running: `restore` refuses on lock conflict. Stop the
  server before retrying.
- Schema version mismatch (backup newer than binary): `restore` refuses. The
  user must upgrade the binary to match or exceed the backup's schema version.
- Migration failure during restore: the production target is unchanged;
  failure affects only staging. Normal success/error removes that invocation's
  staging directory and sidecars; crash remnants are never reused or overwritten
  by a later restore. Restore a pre-upgrade backup with the older
  binary to downgrade. Lifelong traffic totals are included even after raw
  history pruning; the master key must be backed up separately.

## Authority

- Forward-only migration policy: constraint #13
- CLI subcommand names: AGENTS.md naming section (`backup`, `restore`)
- Storage policy: `docs/plan/13-storage.md`
- Acceptance: BACKUP-001 through BACKUP-004

## Verification

- Backup creation: run `deve-sub backup --output /tmp/test.tar`, verify the
  archive contains manifest, database, config, metadata. Acceptance:
  BACKUP-001.
- Backup contents: open the snapshot database, verify row counts match the
  manifest. Acceptance: BACKUP-002.
- Restore: run `deve-sub restore --input /tmp/test.tar` on a fresh instance,
  verify the database is restored and the server starts. Acceptance:
  BACKUP-003.
- Forward migration: create a backup from an older schema version, restore on
  a newer binary, verify migrations run forward and data is intact.
  Acceptance: BACKUP-004.
- `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test` all pass.
- `python3 scripts/check_docs.py` passes.
