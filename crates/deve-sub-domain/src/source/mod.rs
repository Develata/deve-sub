//! Source domain module: source aggregate, snapshot entity, and port traits.
//!
//! A source is a subscription URL that is periodically fetched and parsed
//! into the unified node pool. Each refresh creates a snapshot recording
//! the fetched content and resulting node count. See
//! `docs/plan/milestones/M4-sources-and-node-pool.md`.

pub mod entity;
pub mod error;
mod import;
pub mod ports;
pub mod recovery;
pub mod refresh_job;
pub mod snapshot;
pub mod source_item;

pub use entity::{Source, SourceConfigUpdate, SourceFilterRules, SourceType};
pub use error::SourceError;
pub use import::{ImportOutcome, ImportResult};
pub use ports::{
    NodeFilter, NodePoolEntry, NodePoolPage, NodePoolRepository, PoolMetaRepository,
    ReconcileEntry, ReconcileInput, ReconcileResult, SourcePage, SourceRefreshJobRepository,
    SourceRepository, SourceSnapshotRepository,
};
pub use refresh_job::{RefreshPhase, SourceRefreshJob, SourceRefreshJobStatus};
pub use snapshot::SourceSnapshot;
pub use source_item::{ItemParseStatus, SourceItem};
