use super::*;
use deve_sub_contract::ListNodesResponse;

async fn read_page(router: &axum::Router, cookie: &str, query: &str) -> ListNodesResponse {
    let response = router
        .clone()
        .oneshot(with_cookie(get(&format!("/api/v1/nodes?{query}")), cookie))
        .await
        .expect("list nodes");
    assert_eq!(response.status(), StatusCode::OK);
    serde_json::from_value(body_to_json(response).await).expect("node page")
}

#[tokio::test]
async fn full_filtered_page_reports_only_matching_continuation() {
    let app = TestApp::new().await;
    let router = app.router();
    let cookie = setup_and_login(&router).await;
    let ids = import_two_nodes(&router, &cookie).await;

    for id in &ids {
        let request = Request::builder()
            .method("PATCH")
            .uri(format!("/api/v1/nodes/{id}/region"))
            .header("content-type", "application/json")
            .body(Body::from(r#"{"region":"US"}"#))
            .expect("set region request");
        let response = router
            .clone()
            .oneshot(with_cookie(request, &cookie))
            .await
            .expect("set region");
        assert_eq!(response.status(), StatusCode::OK);
    }
    let disabled = serde_json::json!({"node_ids": [&ids[1]], "enabled": false});
    let response = router
        .clone()
        .oneshot(with_cookie(
            post_json("/api/v1/nodes/batch-enabled", &disabled.to_string()),
            &cookie,
        ))
        .await
        .expect("disable later node");
    assert_eq!(response.status(), StatusCode::OK);

    let query = "protocol=Trojan&region=US&limit=1";
    let active = read_page(&router, &cookie, query).await;
    assert_eq!(active.nodes.len(), 1);
    assert_eq!(active.nodes[0].id, ids[0]);
    assert_eq!(
        active.next_cursor, None,
        "disabled node does not extend page"
    );

    let query = format!("{query}&include_inactive=true");
    let first = read_page(&router, &cookie, &query).await;
    assert_eq!(first.nodes.len(), 1);
    assert_eq!(first.nodes[0].id, ids[0]);
    assert_eq!(first.next_cursor.as_deref(), Some(ids[0].as_str()));

    let cursor = first.next_cursor.expect("one node remains");
    let last = read_page(&router, &cookie, &format!("{query}&cursor={cursor}")).await;
    assert_eq!(last.nodes.len(), 1);
    assert_eq!(last.nodes[0].id, ids[1]);
    assert_eq!(last.next_cursor, None);
}

#[tokio::test]
async fn unreadable_node_fails_only_on_its_own_page() {
    let app = TestApp::new().await;
    let router = app.router();
    let cookie = setup_and_login(&router).await;
    let ids = import_two_nodes(&router, &cookie).await;
    let db_file = app._dir.path().join("test.db");
    let pool = sqlx::sqlite::SqlitePool::connect(&format!("sqlite://{}", db_file.display()))
        .await
        .expect("fixture database");
    sqlx::query("UPDATE nodes SET authentication_json_encrypted = X'FF' WHERE id = ?")
        .bind(&ids[1])
        .execute(&pool)
        .await
        .expect("simulate unreadable stored value");
    pool.close().await;

    let first = read_page(&router, &cookie, "limit=1").await;
    assert_eq!(first.nodes.len(), 1);
    assert_eq!(first.nodes[0].id, ids[0]);
    let cursor = first.next_cursor.expect("one node remains");
    assert_eq!(cursor, ids[0]);

    let unreadable = router
        .oneshot(with_cookie(
            get(&format!("/api/v1/nodes?limit=1&cursor={cursor}")),
            &cookie,
        ))
        .await
        .expect("read unreadable row");
    assert_eq!(unreadable.status(), StatusCode::INTERNAL_SERVER_ERROR);
}

#[tokio::test]
async fn invalid_chain_does_not_extend_an_active_page_or_break_earlier_diagnostics() {
    let app = TestApp::new().await;
    let router = app.router();
    let cookie = setup_and_login(&router).await;
    let ids = import_two_nodes(&router, &cookie).await;
    let imported = router
        .clone()
        .oneshot(with_cookie(
            post_json(
                "/api/v1/nodes/import",
                r#"{"source_type":"uri_list","content":"trojan://fixture@dependent.example:443#dependent"}"#,
            ),
            &cookie,
        ))
        .await
        .expect("import dependent");
    assert_eq!(imported.status(), StatusCode::OK);
    let imported = body_to_json(imported).await;
    let dependent = imported["outcomes"][0]["data"].as_str().expect("node ID");
    let db_file = app._dir.path().join("test.db");
    let pool = sqlx::sqlite::SqlitePool::connect(&format!("sqlite://{}", db_file.display()))
        .await
        .expect("fixture database");
    sqlx::query("UPDATE nodes SET chain_json = ? WHERE id = ?")
        .bind(serde_json::json!([ids[1]]).to_string())
        .bind(dependent)
        .execute(&pool)
        .await
        .expect("dependent chain");
    for broken_chain in ["[invalid", "{}", "[null]", r#"["absent"]"#] {
        sqlx::query("UPDATE nodes SET chain_json = ? WHERE id = ?")
            .bind(broken_chain)
            .bind(&ids[1])
            .execute(&pool)
            .await
            .expect("simulate a damaged chain");

        let active = read_page(&router, &cookie, "limit=1").await;
        assert_eq!(active.nodes.len(), 1, "{broken_chain}");
        assert_eq!(active.nodes[0].id, ids[0], "{broken_chain}");
        assert_eq!(active.next_cursor, None, "{broken_chain}");

        let first = read_page(&router, &cookie, "limit=1&include_inactive=true").await;
        assert_eq!(first.nodes.len(), 1, "{broken_chain}");
        assert_eq!(first.nodes[0].id, ids[0], "{broken_chain}");
        assert_eq!(
            first.next_cursor.as_deref(),
            Some(ids[0].as_str()),
            "{broken_chain}"
        );
        let failed = router
            .clone()
            .oneshot(with_cookie(
                get(&format!(
                    "/api/v1/nodes?limit=1&include_inactive=true&cursor={}",
                    ids[0]
                )),
                &cookie,
            ))
            .await
            .expect("read damaged chain");
        assert_eq!(
            failed.status(),
            StatusCode::INTERNAL_SERVER_ERROR,
            "{broken_chain}"
        );
    }
    pool.close().await;
}
