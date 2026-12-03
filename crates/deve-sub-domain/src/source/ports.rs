//! Port traits for source storage.

use async_trait::async_trait;

use deve_sub_kernel::{SourceId, SourceRefreshJobId, SourceSnapshotId, Timestamp};

use super::error::SourceError;
pub use super::import::{ImportOutcome, ImportResult};
use super::refresh_job::{RefreshPhase, SourceRefreshJob};
use super::{Source, SourceConfigUpdate, SourceSnapshot};
mod node_pool;

pub use node_pool::{
    NodeFilter, NodePoolEntry, NodePoolPage, NodePoolRepository, PoolMetaRepository,
    ReconcileEntry, ReconcileInput, ReconcileResult,
};

/// A bounded page of sources in ascending ID order.
pub struct SourcePage {
    /// Sources returned for the current page.
    pub sources: Vec<Source>,
    /// The last returned ID when at least one more source exists.
    pub next_cursor: Option<SourceId>,
}

/// Storage boundary for source aggregates.
#[async_trait]
pub trait SourceRepository: Send + Sync {
    /// Disable after failure only if the current persisted keep-on-fail policy
    /// requires it and this job still owns the Running lease. A reclaimed
    /// runner cannot disable configuration edited after its lease expired.
    async fn disable_after_failure(
        &self,
        id: SourceId,
        job_id: SourceRefreshJobId,
    ) -> Result<(), SourceError>;

    /// Create a new source. Returns [`SourceError::NameExists`] if the name
    /// is already taken.
    async fn create(&self, source: &Source) -> Result<(), SourceError>;

    /// Find a source by ID.
    async fn find_by_id(&self, id: SourceId) -> Result<Option<Source>, SourceError>;

    /// Find a source by name.
    async fn find_by_name(&self, name: &str) -> Result<Option<Source>, SourceError>;

    /// List sources with cursor pagination.
    ///
    /// Returns up to `limit` sources whose ULID is strictly greater than
    /// `cursor` (or all sources if `cursor` is `None`), ordered by `id`.
    async fn list(&self, cursor: Option<SourceId>, limit: u32) -> Result<Vec<Source>, SourceError>;

    /// List a page after the exclusive ID cursor, clamping the limit to 1–100.
    /// Page contents and continuation are determined from the same read.
    async fn list_page(
        &self,
        cursor: Option<SourceId>,
        limit: u32,
    ) -> Result<SourcePage, SourceError>;

    /// Update an existing source. Returns [`SourceError::SourceNotFound`]
    /// if the source does not exist, or `RefreshInProgress` while a Running
    /// job owns the source. Success invalidates the active fetch validator.
    async fn update(&self, source: &Source) -> Result<(), SourceError>;

    /// Atomically edit current configuration without replacing omitted secrets
    /// or transport settings. The returned source and cache invalidation share
    /// the write transaction. Missing sources return [`SourceError::SourceNotFound`].
    /// A Running refresh returns `RefreshInProgress`; successful edits invalidate
    /// the active fetch validator while preserving last-good snapshot contents.
    async fn update_config(&self, update: &SourceConfigUpdate) -> Result<Source, SourceError>;

    /// Delete a source and all its snapshots, items, and source bindings.
    async fn delete(&self, id: SourceId) -> Result<(), SourceError>;
}

/// Storage boundary for source snapshots.
#[async_trait]
pub trait SourceSnapshotRepository: Send + Sync {
    /// Create a new snapshot and deactivate the previous active snapshot
    /// for the same source in a single transaction.
    async fn create(&self, snapshot: &SourceSnapshot) -> Result<(), SourceError>;

    /// Find the active snapshot for a source.
    async fn find_active(&self, source_id: SourceId)
    -> Result<Option<SourceSnapshot>, SourceError>;

    /// Find the active snapshot for each of the given source IDs in a single
    /// query (batch fetch).
    ///
    /// Returns a map keyed by [`SourceId`]. Sources without an active snapshot
    /// are absent from the result. Used by the scheduler to check all due
    /// sources in one query instead of N `find_active` calls.
    async fn find_active_for_sources(
        &self,
        source_ids: &[SourceId],
    ) -> Result<std::collections::HashMap<SourceId, SourceSnapshot>, SourceError>;

    /// List snapshots for a source, newest first.
    async fn list_for_source(
        &self,
        source_id: SourceId,
        limit: u32,
    ) -> Result<Vec<SourceSnapshot>, SourceError>;

    /// Find a snapshot by ID.
    async fn find_by_id(&self, id: SourceSnapshotId)
    -> Result<Option<SourceSnapshot>, SourceError>;

    /// Bump the active snapshot's `fetched_at` to `now` without creating a
    /// new snapshot row.
    ///
    /// WHY: the scheduler computes "due" as
    /// `now - snapshot.fetched_at >= update_interval_secs`. On a 304 Not
    /// Modified the refresh returns early without inserting a new snapshot,
    /// so `fetched_at` never advances and a source that consistently returns
    /// 304 is re-fetched every tick (60s) instead of every
    /// `update_interval_secs`. This method resets the due timer on 304 so
    /// the interval is honored (SRC-014). The write transaction validates the
    /// job's Running lease and source ownership and commits Completed together
    /// with fetched_at; a stale runner cannot touch newer configuration.
    async fn touch_fetched_at(
        &self,
        source_id: SourceId,
        job_id: SourceRefreshJobId,
        now: Timestamp,
    ) -> Result<(), SourceError>;
}

/// Storage boundary for source refresh jobs (B-15).
///
/// Each refresh attempt creates one job row. The per-source lease is
/// enforced by a partial UNIQUE index at the DB level: at most one
/// `Running` job per source. The runner creates a job (Pending → Running),
/// updates the phase as it progresses, and writes a terminal status
/// (Completed / Failed / Cancelled) when done.
#[async_trait]
pub trait SourceRefreshJobRepository: Send + Sync {
    /// Create a new refresh job row in `Pending` status.
    ///
    /// Returns [`SourceError::RefreshInProgress`] if a `Running` job already
    /// exists for this source (the lease is held). This is the application-
    /// level lease check; the DB-level partial unique index is the final
    /// defense-in-depth guarantee.
    async fn create(&self, job: &SourceRefreshJob) -> Result<(), SourceError>;

    /// Find a refresh job by ID.
    async fn find_by_id(
        &self,
        id: deve_sub_kernel::SourceRefreshJobId,
    ) -> Result<Option<SourceRefreshJob>, SourceError>;

    /// Find the Running job for a source, if any. Used by the scheduler to
    /// check whether a source is already being refreshed before starting a
    /// new refresh (the lease check).
    async fn find_running_for_source(
        &self,
        source_id: SourceId,
    ) -> Result<Option<SourceRefreshJob>, SourceError>;

    /// Transition a job to `Running` status. Called by the runner when it
    /// picks up the job. Returns [`SourceError::RefreshInProgress`] if
    /// another job is already Running for this source (lease contention).
    async fn mark_running(
        &self,
        id: deve_sub_kernel::SourceRefreshJobId,
    ) -> Result<(), SourceError>;

    /// Update the job's current phase (progress indicator). Called before
    /// each phase: fetching, parsing, enriching, reconciling, publishing.
    /// Also refreshes `started_at` as a heartbeat so the scheduler's
    /// stale-lease sweep does not kill a long-running but active job
    /// (P0-10).
    async fn update_phase(
        &self,
        id: deve_sub_kernel::SourceRefreshJobId,
        phase: RefreshPhase,
    ) -> Result<(), SourceError>;

    /// Mark a job as completed with reconcile counts and not_modified flag.
    async fn mark_completed(
        &self,
        id: deve_sub_kernel::SourceRefreshJobId,
        new_nodes: u64,
        duplicate_nodes: u64,
        reactivated_nodes: u64,
        missing_nodes: u64,
        not_modified: bool,
    ) -> Result<(), SourceError>;

    /// Mark a job as failed with an error message.
    async fn mark_failed(
        &self,
        id: deve_sub_kernel::SourceRefreshJobId,
        error_message: &str,
    ) -> Result<(), SourceError>;

    /// Mark a job as cancelled. Called when a cancel signal is received or
    /// on shutdown. Best-effort — the job may have already completed.
    async fn mark_cancelled(
        &self,
        id: deve_sub_kernel::SourceRefreshJobId,
    ) -> Result<(), SourceError>;

    /// Delete a job row. Used to reclaim an orphaned `Pending` row when the
    /// subsequent `mark_running` fails the lease (another caller won the
    /// lease). Without this, the loser's `Pending` row persists until the
    /// next process restart because `recover_stale_jobs` only targets
    /// `Running` rows (SRC-015).
    async fn delete(&self, id: deve_sub_kernel::SourceRefreshJobId) -> Result<(), SourceError>;

    /// List recent refresh jobs for a source, newest first.
    async fn list_for_source(
        &self,
        source_id: SourceId,
        limit: u32,
    ) -> Result<Vec<SourceRefreshJob>, SourceError>;

    /// Mark all jobs left in `Pending` or `Running` status as `Failed`
    /// (crash recovery on startup, constraint #20).
    ///
    /// WHY: if the process crashes mid-refresh, the job row stays in
    /// `Running` forever. Because the per-source lease is enforced by a
    /// partial UNIQUE index on `(source_id) WHERE status = 'R'`, a stuck
    /// Running row blocks all future refreshes for that source. This method
    /// releases those orphaned leases. Returns the count of recovered jobs.
    async fn recover_crashed_jobs(&self) -> Result<u64, SourceError>;

    /// Mark `Running` jobs whose `started_at` is older than `cutoff` as
    /// `Failed` (scheduler tick lease sweep).
    ///
    /// WHY: a refresh that has not progressed in `max_age` is presumed dead
    /// — the runner task may have been killed by the OS, panicked without
    /// unwinding, or the host lost power. Unlike
    /// [`recover_crashed_jobs`](Self::recover_crashed_jobs) (a blanket
    /// startup sweep), this is a bounded age-based check run at each
    /// scheduler tick so a hung job does not hold the lease for the entire
    /// uptime. Returns the count of recovered jobs.
    ///
    /// `started_at` is refreshed on each phase transition (heartbeat), so
    /// `cutoff` effectively means "no phase transition in this duration" —
    /// not "total job duration" (P0-10).
    async fn recover_stale_jobs(&self, cutoff: Timestamp, reason: &str)
    -> Result<u64, SourceError>;
}
