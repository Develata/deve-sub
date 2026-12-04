#![allow(clippy::expect_used, clippy::unwrap_used)]

//! Mock HTTP transport concurrency smoke (not application throughput).
//!
//! Starts a loopback mock server and completes 500 requests with bounded concurrency.

use futures_util::{StreamExt, stream};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

async fn start_mock_server() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    // WHY `Connection: close`: the mock closes the socket after one response.
    // Without this header, reqwest's connection pool keeps the socket in the
    // idle pool and reuses it for the next request, hitting a reset. Telling
    // the client to close after each response matches the server's behavior.
    let response = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok";

    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                return;
            };
            tokio::spawn(async move {
                // Closing with unread request bytes can reset the connection.
                let mut headers = [0; 1024];
                let mut len = 0;
                while !headers[..len].ends_with(b"\r\n\r\n") {
                    assert!(len < headers.len(), "mock request headers too large");
                    let read = sock.read(&mut headers[len..]).await.expect("read request");
                    assert!(read > 0, "mock request ended before the header terminator");
                    len += read;
                }
                sock.write_all(response).await.expect("write mock response");
                sock.shutdown().await.expect("close mock response");
            });
        }
    });

    format!("http://{addr}")
}

#[tokio::test(flavor = "multi_thread")]
async fn mock_http_transport_concurrency_smoke() {
    let base_url = start_mock_server().await;
    // WHY: this smoke targets the loopback fixture; inherited host proxies
    // can route requests elsewhere and turn the check into an environment test.
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(10))
        .build()
        .expect("loopback client");
    // Bound simultaneous connections below the default macOS listen backlog.
    let concurrency = 64;
    let total = 500;

    let start = std::time::Instant::now();
    let completed = stream::iter(0..total)
        .map(|_| async {
            let response = client.get(&base_url).send().await.expect("request");
            assert_eq!(response.status(), reqwest::StatusCode::OK);
            assert_eq!(
                response.bytes().await.expect("response body").as_ref(),
                b"ok"
            );
        })
        .buffer_unordered(concurrency)
        .count()
        .await;
    assert_eq!(completed, total);

    let elapsed = start.elapsed();
    let rps = total as f64 / elapsed.as_secs_f64();

    println!("Mock transport smoke: {total} requests at concurrency {concurrency}");
    println!("  elapsed: {elapsed:.2?}");
    println!("  throughput: {rps:.0} req/s");
    println!("  per-request: {:.2?}", elapsed / total as u32);

    // Completion is the smoke invariant; transport timing is diagnostic only.
}
