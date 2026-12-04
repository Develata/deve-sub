//! NODE-016: cancellation interrupts outstanding work and retains completed samples.

use super::*;
use async_trait::async_trait;
use deve_sub_application::probe::DEFAULT_CONCURRENCY;
use deve_sub_domain::{ErrorClass, LatencyResult, Node};
use deve_sub_kernel::NodeId;
use std::collections::{HashMap, HashSet};
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::time::{sleep, timeout};

const COMPLETED_PORT: u16 = 4000;
const TEST_DEADLINE: Duration = Duration::from_secs(5);

struct BlockingProbe {
    started: mpsc::UnboundedSender<NodeId>,
    dropped: mpsc::UnboundedSender<NodeId>,
}

struct ProbeDrop<'a> {
    id: NodeId,
    sender: &'a mpsc::UnboundedSender<NodeId>,
}

impl Drop for ProbeDrop<'_> {
    fn drop(&mut self) {
        let _ = self.sender.send(self.id);
    }
}

#[async_trait]
impl LatencyProbe for BlockingProbe {
    async fn probe(&self, node: &Node, _timeout: Duration) -> LatencyResult {
        if node.endpoint.port == COMPLETED_PORT {
            return LatencyResult {
                node_id: node.id,
                rtt_ms: Some(7),
                error_class: ErrorClass::Ok,
            };
        }

        let _drop = ProbeDrop {
            id: node.id,
            sender: &self.dropped,
        };
        self.started.send(node.id).expect("probe started");
        // There is no network or timer that can complete this measurement.
        std::future::pending().await
    }
}

#[tokio::test]
async fn batch_cancel_probe_run_aborts_inflight_and_skips_pending() {
    assert_cancellation(false).await;
}

#[tokio::test]
async fn batch_cancel_probe_run_preserves_completed_measurements() {
    assert_cancellation(true).await;
}

async fn assert_cancellation(complete_first: bool) {
    let mut app = TestApp::new().await;
    let (started, mut starts) = mpsc::unbounded_channel();
    let (dropped, mut drops) = mpsc::unbounded_channel();
    app.state.tcp_probe = Arc::new(BlockingProbe { started, dropped });
    let router = app.router();
    let cookie = setup_and_login(&router).await;

    let mut nodes = Vec::new();
    let first_pending = usize::from(complete_first);
    for offset in (1 - first_pending)..DEFAULT_CONCURRENCY + 2 {
        let port = usize::from(COMPLETED_PORT) + offset;
        let uri = format!("trojan://fixture@node.example.com:{port}#fixture-{port}");
        nodes.push(import_node(&router, &cookie, &uri).await);
    }

    let response = router
        .clone()
        .oneshot(with_cookie(
            post_json(
                "/api/v1/probe-runs",
                &serde_json::json!({"probe_type": "tcp_connect", "node_ids": nodes}).to_string(),
            ),
            &cookie,
        ))
        .await
        .expect("start");
    assert_eq!(response.status(), StatusCode::CREATED);
    let run_id = body_to_json(response).await["run"]["id"]
        .as_str()
        .expect("run id")
        .to_owned();

    let started_ids = timeout(TEST_DEADLINE, async {
        let mut ids = HashSet::new();
        for _ in 0..DEFAULT_CONCURRENCY {
            assert!(ids.insert(starts.recv().await.expect("probe start")));
        }
        ids
    })
    .await
    .expect("fill the probe runner before cancelling");

    let response = router
        .clone()
        .oneshot(with_cookie(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/probe-runs/{run_id}/cancel"))
                .body(Body::empty())
                .expect("cancel request"),
            &cookie,
        ))
        .await
        .expect("cancel");
    assert_eq!(response.status(), StatusCode::OK);

    let run = timeout(TEST_DEADLINE, async {
        loop {
            let response = router
                .clone()
                .oneshot(with_cookie(
                    get(&format!("/api/v1/probe-runs/{run_id}")),
                    &cookie,
                ))
                .await
                .expect("poll");
            assert_eq!(response.status(), StatusCode::OK);
            let run = body_to_json(response).await["run"].take();
            if matches!(
                run["status"].as_str(),
                Some("completed" | "cancelled" | "failed")
            ) {
                break run;
            }
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("cancellation interrupts blocked probes");

    assert_eq!(run["status"], "cancelled");
    assert!(starts.try_recv().is_err(), "queued probe must never start");
    let dropped_ids = std::iter::from_fn(|| drops.try_recv().ok()).collect::<HashSet<_>>();
    assert_eq!(dropped_ids, started_ids);

    let results = run["results"].as_array().expect("results");
    assert_eq!(results.len(), nodes.len());
    let by_id = results
        .iter()
        .map(|result| (result["node_id"].as_str().expect("node id"), result))
        .collect::<HashMap<_, _>>();
    if complete_first {
        let completed = by_id[nodes[0].as_str()];
        assert_eq!(completed["skipped"], false);
        assert_eq!(completed["rtt_ms"], 7);
    }
    for id in &nodes[first_pending..] {
        assert_eq!(by_id[id.as_str()]["skipped"], true, "node {id}");
        assert!(by_id[id.as_str()]["rtt_ms"].is_null(), "node {id}");
        assert_eq!(by_id[id.as_str()]["error_class"], "ok", "node {id}");
    }

    let history = router
        .oneshot(with_cookie(
            get(&format!("/api/v1/nodes/{}/latency", nodes[0])),
            &cookie,
        ))
        .await
        .expect("latency history");
    assert_eq!(history.status(), StatusCode::OK);
    let json = body_to_json(history).await;
    let records = json["records"].as_array().expect("records");
    assert_eq!(records.len(), first_pending);
    if let Some(record) = records.first() {
        assert_eq!(record["rtt_ms"], 7);
    }
}
