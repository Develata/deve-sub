use super::*;
use deve_sub_contract::ListSourcesResponse;
use deve_sub_domain::{Source, SourceType};
use deve_sub_kernel::SourceId;

async fn insert_source(app: &TestApp, sequence: u128) -> String {
    let mut source = Source::new(
        &format!("source-{sequence}"),
        SourceType::Base64,
        "https://example.com/subscription".to_owned(),
    );
    // A fixed timestamp exercises the ULID tie-break independently of insertion order.
    let timestamp_ms = 1_700_000_000_000_u128;
    source.id = SourceId::from_ulid(ulid::Ulid::from((timestamp_ms << 80) | sequence));
    app.state.source_repo.create(&source).await.expect("source");
    source.id.to_string()
}

async fn page(router: &axum::Router, cookie: &str, query: &str) -> ListSourcesResponse {
    let response = router
        .clone()
        .oneshot(with_cookie(
            get(&format!("/api/v1/sources?{query}")),
            cookie,
        ))
        .await
        .expect("list sources");
    assert_eq!(response.status(), StatusCode::OK);
    let body = axum::body::to_bytes(response.into_body(), 128 * 1024)
        .await
        .expect("source page body");
    serde_json::from_slice(&body).expect("source page")
}

#[tokio::test]
async fn src001_full_page_has_cursor_only_with_remaining_sources() {
    let app = TestApp::new().await;
    let router = app.router();
    let cookie = setup_and_login(&router).await;
    let mut ids = Vec::new();
    for sequence in (1..=100).rev() {
        ids.push(insert_source(&app, sequence).await);
    }
    ids.reverse();

    let full = page(&router, &cookie, "limit=100").await;
    assert_eq!(
        full.sources
            .iter()
            .map(|source| &source.id)
            .collect::<Vec<_>>(),
        ids.iter().collect::<Vec<_>>(),
    );
    assert_eq!(
        full.next_cursor, None,
        "a full last page must end pagination"
    );

    let new_id = insert_source(&app, 101).await;
    let first = page(&router, &cookie, "limit=100").await;
    assert_eq!(
        first
            .sources
            .iter()
            .map(|source| &source.id)
            .collect::<Vec<_>>(),
        ids.iter().collect::<Vec<_>>(),
    );
    assert_eq!(first.next_cursor.as_ref(), ids.last());

    let cursor = first.next_cursor.expect("one source remains");
    let last = page(&router, &cookie, &format!("limit=1&cursor={cursor}")).await;
    assert_eq!(last.sources.len(), 1);
    assert_eq!(last.sources[0].id, new_id);
    assert_eq!(last.next_cursor, None);
}

#[tokio::test]
async fn src001_later_unreadable_source_does_not_hide_current_page() {
    let app = TestApp::new().await;
    let first_id = insert_source(&app, 1).await;
    let later_id = insert_source(&app, 2).await;
    let db_file = app._dir.path().join("test.db");
    let pool = sqlx::sqlite::SqlitePool::connect(&format!("sqlite://{}", db_file.display()))
        .await
        .expect("fixture database");
    sqlx::query("UPDATE sources SET url_encrypted = X'FF' WHERE id = ?")
        .bind(later_id)
        .execute(&pool)
        .await
        .expect("simulate an unreadable stored value");
    pool.close().await;

    let router = app.router();
    let cookie = setup_and_login(&router).await;
    let first = page(&router, &cookie, "limit=1").await;
    assert_eq!(first.sources.len(), 1);
    assert_eq!(first.sources[0].id, first_id);
    assert_eq!(first.next_cursor.as_deref(), Some(first_id.as_str()));

    let response = router
        .oneshot(with_cookie(
            get(&format!("/api/v1/sources?limit=1&cursor={first_id}")),
            &cookie,
        ))
        .await
        .expect("read the page containing the unreadable source");
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
}
