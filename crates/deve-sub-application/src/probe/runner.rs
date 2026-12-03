//! Probe runner: batch latency probing with bounded concurrency,
//! observable progress, and cancellation support (constraint #20).
//!
//! The runner is a built-in background job, not a separate service. It is
//! observable (ProbeRun status + per-node results queryable), cancellable
//! (cancellation token, NODE-016), and safely shut down on server stop. See
//! `docs/plan/milestones/M7-probes-and-detection.md` §"Probe runner".

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use deve_sub_domain::{
    ErrorClass, LatencyProbe, LatencyRecord, LatencyRecordRepository, LatencyResult,
    NodePoolRepository, ProbeError, ProbeRunRepository, ProbeRunResult, ProbeRunStatus, ProbeType,
};
use deve_sub_kernel::{LatencyRecordId, NodeId, ProbeRunId, Timestamp};
use futures_util::stream::{self, StreamExt};
use tokio_util::sync::CancellationToken;

/// Default per-probe timeout (5 seconds).
pub const DEFAULT_PROBE_TIMEOUT: Duration = Duration::from_secs(5);

/// Default concurrency limit (32 concurrent probes).
pub const DEFAULT_CONCURRENCY: usize = 32;

/// Configuration for a probe runner execution.
#[derive(Debug, Clone)]
pub struct RunnerConfig {
    pub timeout: Duration,
    pub concurrency: usize,
}

impl Default for RunnerConfig {
    fn default() -> Self {
        Self {
            timeout: DEFAULT_PROBE_TIMEOUT,
            concurrency: DEFAULT_CONCURRENCY,
        }
    }
}

/// Dependencies injected into a probe runner execution: the probe adapter and
/// the repositories the runner reads from / writes to. Grouping them keeps
/// `execute_probe_run` under the clippy argument limit.
#[derive(Clone)]
pub struct RunnerDeps {
    pub probe: Arc<dyn LatencyProbe>,
    pub pool_repo: Arc<dyn NodePoolRepository>,
    pub run_repo: Arc<dyn ProbeRunRepository>,
    pub latency_repo: Arc<dyn LatencyRecordRepository>,
}

/// Execute a probe run: probe each node with bounded concurrency, update
/// the run status and results as probes complete, and respect cancellation.
///
/// This is the public entry point. It wraps [`execute_probe_run_inner`] and
/// ensures that any unexpected error writes a `Failed` terminal status, so
/// no run is left in `Pending` or `Running` (B-14).
///
/// # Cancellation
/// Cancellation drops in-flight probes, skips remaining nodes and retains
/// completed measurements. The run status becomes `Cancelled`.
///
/// # Errors
/// Returns [`ProbeError::Storage`] if a repository update fails. The `Failed`
/// status is written best-effort before returning.
pub async fn execute_probe_run(
    run_id: ProbeRunId,
    node_ids: Vec<NodeId>,
    probe_type: ProbeType,
    deps: RunnerDeps,
    cancellation: CancellationToken,
    config: RunnerConfig,
) -> Result<(), ProbeError> {
    let mut run_results = Vec::new();
    let result = execute_probe_run_inner(
        run_id,
        node_ids,
        probe_type,
        deps.clone(),
        cancellation,
        config,
        &mut run_results,
    )
    .await;

    if let Err(ref e) = result {
        tracing::error!(error = %e, %run_id, "probe run failed, writing Failed status");
        let _ = persist_outcome(
            deps.run_repo.as_ref(),
            run_id,
            ProbeRunStatus::Failed,
            &run_results,
        )
        .await;
    }

    result
}

async fn execute_probe_run_inner(
    run_id: ProbeRunId,
    node_ids: Vec<NodeId>,
    probe_type: ProbeType,
    deps: RunnerDeps,
    cancellation: CancellationToken,
    config: RunnerConfig,
    run_results: &mut Vec<ProbeRunResult>,
) -> Result<(), ProbeError> {
    // If the run was cancelled before the runner picked it up, exit without
    // overwriting the terminal status.
    if let Some(existing) = deps.run_repo.find_by_id(run_id).await?
        && existing.status.is_terminal()
    {
        return Ok(());
    }

    // A terminal write can win after the read above, even when the worker
    // never received a cancellation signal. Stop before any probe or history write.
    match deps
        .run_repo
        .update_status(run_id, ProbeRunStatus::Running, &[], None)
        .await
    {
        Ok(()) => {}
        Err(ProbeError::RunAlreadyTerminal) => return Ok(()),
        Err(error) => return Err(error),
    }

    // Dedup node IDs while preserving order (B-14).
    let mut seen = HashSet::new();
    let node_ids: Vec<NodeId> = node_ids.into_iter().filter(|id| seen.insert(*id)).collect();

    // WHY: batch-fetch all nodes in one query (chunked internally by the
    // adapter to respect SQLITE_MAX_VARIABLE_NUMBER) instead of one
    // `get_node` per node inside the probe stream — up to 10k repo
    // round-trips became 1 batch. See R3-20.
    let pool_entries = deps
        .pool_repo
        .get_nodes(&node_ids)
        .await
        .map_err(|e| ProbeError::Storage(e.to_string()))?;
    let node_by_id: std::collections::HashMap<NodeId, deve_sub_domain::Node> = pool_entries
        .into_iter()
        .map(|e| (e.node.id, e.node))
        .collect();

    // Probe each node with bounded concurrency. `buffer_unordered` runs at
    // most `concurrency` futures at a time — unlike the previous JoinSet
    // approach which spawned a Tokio task per node (10k tasks for 10k nodes).
    let results: Vec<(NodeId, Option<LatencyResult>)> = stream::iter(node_ids)
        .map(|node_id| {
            let probe = deps.probe.as_ref();
            let cancellation = &cancellation;
            let timeout = config.timeout;
            let node = node_by_id.get(&node_id);
            async move {
                let Some(node) = node else {
                    return (node_id, None);
                };
                // Poll cancellation first so queued probes never enter the
                // adapter after the signal. The adapter still owns its timeout.
                let result = tokio::select! {
                    biased;
                    () = cancellation.cancelled() => None,
                    result = async { probe.probe(node, timeout).await } => Some(result),
                };
                (node_id, result)
            }
        })
        .buffer_unordered(config.concurrency)
        .collect()
        .await;

    // Process results into run results + latency records.
    run_results.reserve(results.len());
    let mut latency_records: Vec<LatencyRecord> = Vec::with_capacity(results.len());
    for (node_id, result) in results {
        let skipped = result.is_none();
        let (rtt_ms, error_class) =
            result.map_or((None, ErrorClass::Ok), |r| (r.rtt_ms, r.error_class));
        if !skipped {
            latency_records.push(LatencyRecord {
                id: LatencyRecordId::new(),
                run_id,
                node_id,
                probe_type,
                rtt_ms,
                error_class,
                measured_at: Timestamp::now(),
            });
        }
        run_results.push(ProbeRunResult {
            node_id,
            rtt_ms,
            error_class,
            skipped,
        });
    }

    // WHY: Completed must mean eligible history is durable. The outer wrapper
    // retains these diagnostics when persistence fails and records Failed.
    deps.latency_repo.batch_create(&latency_records).await?;

    // Determine final status.
    let final_status = if cancellation.is_cancelled() {
        ProbeRunStatus::Cancelled
    } else {
        ProbeRunStatus::Completed
    };

    persist_outcome(deps.run_repo.as_ref(), run_id, final_status, run_results).await
}

async fn persist_outcome(
    run_repo: &dyn ProbeRunRepository,
    run_id: ProbeRunId,
    status: ProbeRunStatus,
    results: &[ProbeRunResult],
) -> Result<(), ProbeError> {
    let completed_at = Some(Timestamp::now());
    // WHY: preserve an already committed terminal outcome, while keeping the
    // runner's diagnostics even when history persistence failed or cancel won.
    match run_repo
        .update_status(run_id, status, results, completed_at)
        .await
    {
        Ok(()) => Ok(()),
        Err(ProbeError::RunAlreadyTerminal) => {
            run_repo.update_results(run_id, results, completed_at).await
        }
        Err(e) => Err(e),
    }
}

#[cfg(test)]
#[path = "runner_tests.rs"]
mod tests;
