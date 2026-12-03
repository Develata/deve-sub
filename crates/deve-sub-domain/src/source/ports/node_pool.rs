//! Storage port and projections for node-pool operations.

use async_trait::async_trait;

use deve_sub_kernel::{NodeId, Revision, SourceId, SourceRefreshJobId, Timestamp};

use crate::node_override::{NodeOverride, Tag};
use crate::source::source_item::ItemParseStatus;
use crate::source::{SourceError, SourceSnapshot};
use crate::{Node, ProtocolKind};

/// One entry from a parsed source refresh, ready for reconciliation.
///
/// The application layer creates one `ReconcileEntry` per parsed item. The
/// reconciler inserts a [`SourceItem`](crate::source::SourceItem) for each entry and upserts the node
/// into the pool when `node` is `Some`.
#[derive(Debug, Clone)]
pub struct ReconcileEntry {
    /// Raw text of the entry (share URI or serialized fragment).
    pub raw_uri: String,
    /// Initial parse status from the parser. The reconciler may upgrade
    /// `Parsed` to `Duplicate` if the node already exists in the pool.
    pub initial_status: ItemParseStatus,
    /// Parsed node, if the entry produced one. `None` for `Failed` entries.
    /// `Some` for `Parsed` and `Unsupported` entries.
    pub node: Option<Node>,
}

/// Input for [`NodePoolRepository::reconcile`].
#[derive(Debug, Clone)]
pub struct ReconcileInput<'a> {
    /// The source being refreshed.
    pub source_id: SourceId,
    /// Running job whose lease and completion commit with publication.
    /// Direct repository imports may omit this; refresh runners must supply it.
    pub job_id: Option<SourceRefreshJobId>,
    /// The new snapshot to create (deactivates the previous active one).
    pub snapshot: &'a SourceSnapshot,
    /// Parsed entries from the fetched content.
    pub entries: &'a [ReconcileEntry],
}

/// Result of a successful reconciliation.
#[derive(Debug, Clone, Default)]
pub struct ReconcileResult {
    /// Nodes newly inserted into the pool.
    pub new_nodes: u64,
    /// Nodes already in the pool (duplicate of an existing active node).
    pub duplicate_nodes: u64,
    /// Nodes that were missing and have been reactivated.
    pub reactivated_nodes: u64,
    /// Nodes previously bound to this source that are no longer present.
    pub missing_nodes: u64,
}

/// A node plus its pool-side metadata, returned by node pool queries.
///
/// The [`Node`] aggregate carries protocol/endpoint/config but no
/// pool metadata. This wrapper adds the columns the `nodes` table tracks
/// separately: `missing_from_source`, `is_active`, `revision`, and
/// `created_at`. See migration 0004 and `docs/data-model/core-er.md`.
#[derive(Debug, Clone)]
pub struct NodePoolEntry {
    /// The canonical node aggregate.
    pub node: Node,
    /// Whether refresh or deletion withdrew the last remote source of a node
    /// with no independent import.
    /// Missing nodes stay in the pool for diagnostics; they are excluded
    /// from generation. See NODE-011.
    pub missing_from_source: bool,
    /// Whether the node is active (eligible for generation). Defaults to
    /// `true` on insert. Manual disable lands with NODE-004.
    pub is_active: bool,
    /// Optimistic-concurrency revision counter, bumped on each update.
    pub revision: u64,
    /// Row creation time (distinct from the ULID's embedded time and from
    /// `Node::source.imported_at`).
    pub created_at: Timestamp,

    /// Manual override applied to this node, if any. `None` when no
    /// `node_overrides` row exists. The effective node is computed at read
    /// time by the storage adapter: `display_name`, `region`, `enabled`, and
    /// the TLS-bearing fields (`sni`, `skip_cert_verify`, `fingerprint`) are
    /// grafted onto the parsed node when present in the override. See NODE-010
    /// and `deve-sub-storage-sqlite/src/node_row.rs::to_pool_entry`.
    pub override_info: Option<NodeOverride>,

    /// Tags assigned to this node, resolved from the `node_tags` junction.
    pub tags: Vec<Tag>,
}

/// A page of matching node pool entries in ascending ID order.
pub struct NodePoolPage {
    /// Entries returned for the current page.
    pub entries: Vec<NodePoolEntry>,
    /// The last returned ID when another matching entry exists.
    pub next_cursor: Option<NodeId>,
}

/// Filters applied to node pool queries.
///
/// All fields optional; `None` means no filter on that dimension. Used by
/// [`NodePoolRepository::list_nodes`] and the `/api/v1/nodes` route.
#[derive(Debug, Clone, Default)]
pub struct NodeFilter {
    /// Only nodes with this protocol kind.
    pub protocol: Option<ProtocolKind>,
    /// Only nodes whose region equals this value (case-sensitive).
    pub region: Option<String>,
    /// Only nodes whose `missing_from_source` matches.
    pub include_missing: bool,
    /// Only nodes whose `is_active` matches.
    pub include_inactive: bool,
}

impl NodeFilter {
    /// A filter matching active, non-missing nodes only — the default view
    /// for generation.
    #[must_use]
    pub fn active_only() -> Self {
        Self {
            protocol: None,
            region: None,
            include_missing: false,
            include_inactive: false,
        }
    }

    /// A filter matching every node in the pool regardless of state.
    #[must_use]
    pub fn all() -> Self {
        Self {
            protocol: None,
            region: None,
            include_missing: true,
            include_inactive: true,
        }
    }
}

/// Result of a manual node import (NODE-001 / NODE-002).
///
/// Each input URI is classified into one of three outcomes: newly inserted,
/// duplicate of an existing active node, or failed to parse. The counts
/// mirror the per-row `ItemParseStatus` used by source refresh so the UI
/// and CLI can render a single import summary.
#[derive(Debug, Clone, Default)]
pub struct ImportResult {
    /// Nodes newly inserted into the pool.
    pub new_nodes: u64,
    /// Nodes already present (same protocol + host + port, active and
    /// non-missing). Not re-inserted; credentials are NOT overwritten
    /// (NODE-003: do not drop nodes with different credentials).
    pub duplicate_nodes: u64,
    /// Input lines that could not be parsed at all.
    pub failed: u64,
    /// Per-line outcomes for diagnostics. Length equals the input line
    /// count; order preserved. Failed lines carry the raw URI; successful
    /// lines carry the resulting `NodeId`.
    pub outcomes: Vec<ImportOutcome>,
}

/// Per-line outcome of a manual import.
#[derive(Debug, Clone)]
pub enum ImportOutcome {
    /// A new node was inserted; carries its `NodeId`.
    Inserted(NodeId),
    /// The node was a duplicate of an existing active pool entry; carries
    /// the existing node's `NodeId`.
    Duplicate(NodeId),
    /// The line could not be parsed; carries the raw input text.
    Failed(String),
}

/// Storage boundary for the node pool and source reconciliation.
///
/// The [`reconcile`](Self::reconcile) method performs the entire refresh transaction:
/// deactivate the previous snapshot, create the new one, insert source
/// items, dedup and upsert nodes, create source bindings, and mark missing
/// nodes. All in a single database transaction (constraint #19: on failure,
/// preserve the last successful subscription version).
///
/// Query methods ([`list_nodes`](Self::list_nodes), [`get_node`](Self::get_node)) return [`NodePoolEntry`]
/// including pool metadata. [`import_nodes`](Self::import_nodes) inserts manually-provided
/// nodes with dedup but no source binding (NODE-001/002/003).
#[async_trait]
pub trait NodePoolRepository: Send + Sync {
    /// Reconcile a source refresh: create snapshot, insert items, upsert
    /// nodes, mark missing. Atomic — either the entire refresh commits or
    /// nothing changes. With `job_id`, validate its Running lease and source
    /// ownership and commit its Completed outcome in this same transaction.
    async fn reconcile(&self, input: ReconcileInput<'_>) -> Result<ReconcileResult, SourceError>;

    /// List nodes from the pool, optionally filtered, with cursor
    /// pagination by `NodeId`.
    ///
    /// Returns up to `limit` entries whose `NodeId` is strictly greater
    /// than `cursor` (or all if `cursor` is `None`), ordered by `id`.
    /// `filter` selects protocol/region/active/missing subsets.
    async fn list_nodes(
        &self,
        filter: &NodeFilter,
        cursor: Option<NodeId>,
        limit: u32,
    ) -> Result<Vec<NodePoolEntry>, SourceError>;

    /// Read a bounded page and its continuation using the same filters and snapshot.
    async fn list_node_page(
        &self,
        filter: &NodeFilter,
        cursor: Option<NodeId>,
        limit: u32,
    ) -> Result<NodePoolPage, SourceError>;

    /// Get a single node by ID, including pool metadata.
    ///
    /// Returns `None` if no node with the given ID exists.
    async fn get_node(&self, id: NodeId) -> Result<Option<NodePoolEntry>, SourceError>;

    /// Get multiple nodes by ID in a single query (batch fetch).
    ///
    /// Returns one [`NodePoolEntry`] per found ID. IDs that do not exist are
    /// simply absent from the result. The result order is not guaranteed;
    /// callers that need order should index by [`NodeId`]. Used to avoid
    /// N+1 queries in compatibility checks and generation pipelines.
    async fn get_nodes(&self, ids: &[NodeId]) -> Result<Vec<NodePoolEntry>, SourceError>;

    /// Import a batch of pre-parsed nodes manually (NODE-001/002/003).
    ///
    /// Each node is deduplicated against the active pool by node identity
    /// fingerprint (B-12, migration 0017): new identities are inserted; an
    /// identity already active is counted as a duplicate but not overwritten
    /// (the existing node's credentials are preserved — NODE-003; a node
    /// with different credentials has a different fingerprint and is a
    /// distinct entry, not a duplicate). An identity currently marked
    /// `missing_from_source` is reactivated in place instead of reinserted.
    /// No source binding is created; manual nodes exist in the pool without
    /// a `node_source_bindings` row. The entire batch is committed
    /// atomically.
    /// Inserts, duplicates and reactivations all establish independent manual
    /// provenance, retained when remote sources later withdraw the same node.
    async fn import_nodes(&self, nodes: Vec<Node>) -> Result<ImportResult, SourceError>;

    /// List all node chains in the pool. Returns one [`NodeChainEntry`](crate::NodeChainEntry) per
    /// node that has a non-null, non-empty chain. Used for cycle detection
    /// (NODE-018) before persisting a new chain.
    async fn list_node_chains(&self) -> Result<Vec<crate::NodeChainEntry>, SourceError>;

    /// Return the subset of `ids` that exist in the node pool. Used for
    /// batch existence checks (e.g. validating chain references in one
    /// query instead of N `get_node` calls). Order of the result is not
    /// guaranteed; callers that need order should sort or index.
    async fn existing_node_ids(&self, ids: &[NodeId]) -> Result<Vec<NodeId>, SourceError>;

    /// Set or clear a single node's chain (NODE-017). `chain = None` clears
    /// the column (direct connection); `Some(vec)` persists the ordered
    /// node IDs as a JSON array. Implementations must check references and
    /// invoke domain structure/cycle validation in the same protected snapshot
    /// as the write; earlier caller validation cannot replace this guarantee.
    async fn set_node_chain(
        &self,
        node_id: NodeId,
        chain: Option<&[NodeId]>,
    ) -> Result<(), SourceError>;
}

/// Storage boundary for the global pool revision counter.
///
/// The pool revision is a monotonic counter bumped on every node pool
/// mutation (reconcile, import). It serves as a cache-key component for
/// subscription generation so stale cache entries are invalidated when the
/// pool changes. See `docs/plan/milestones/M5-generator-and-v3-template.md`
/// §"Generation cache" and `deve-sub-kernel::Revision`.
#[async_trait]
pub trait PoolMetaRepository: Send + Sync {
    /// Read the current pool revision.
    async fn get_revision(&self) -> Result<Revision, SourceError>;

    /// Atomically bump the pool revision by one and return the new value.
    async fn bump_revision(&self) -> Result<Revision, SourceError>;
}
