//! Source application module: commands and queries for subscription sources.
//!
//! This module orchestrates domain services and port interfaces. It does not
//! execute SQL directly. See `docs/plan/03-architecture.md` §"Lightweight
//! CQRS" and `docs/plan/milestones/M4-sources-and-node-pool.md` for the
//! milestone blueprint.

pub mod commands;
pub mod error;
pub mod fetcher;
pub mod filter;
pub mod geoip;
pub mod node_commands;
pub mod parse;
pub mod refresh;
pub mod scheduler;

pub use commands::{
    CreateSourceParams, ListNodesParams, UpdateSourceParams, create_source, delete_source,
    get_node, get_source, import_nodes, list_node_page, list_nodes, list_sources, update_source,
};
pub use error::SourceAppError;
pub use fetcher::{FetchError, FetchResult, SubscriptionFetcher};
pub use filter::{apply_protocol_filter, apply_region_filter};
pub use geoip::{GeoIpPort, RegionDetection, enrich_regions};
pub use node_commands::{
    UpdateOverrideParams, batch_modify_tags, batch_set_enabled, batch_set_tags, create_tag,
    delete_override, delete_tag, get_override, list_tags, set_manual_region, set_node_chain,
    set_node_tags, update_override, update_tag,
};
pub use parse::{ImportParseResult, ParseContentError, parse_content, parse_for_import};
pub use refresh::{
    RefreshDeps, RefreshResult, execute_refresh_job, recover_crashed_refresh_jobs,
    recover_stale_refresh_jobs, signal_cancel, start_refresh_job,
};
pub use scheduler::RefreshScheduler;
