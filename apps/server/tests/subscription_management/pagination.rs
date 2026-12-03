use super::*;

async fn list(router: &axum::Router, cookie: &str, path: &str) -> serde_json::Value {
    let response = router
        .clone()
        .oneshot(with_cookie(get(path), cookie))
        .await
        .expect("list page");
    assert_eq!(response.status(), StatusCode::OK);
    body_to_json(response).await
}

#[tokio::test]
async fn gen001_full_template_page_ends_when_no_template_remains() {
    let app = TestApp::new().await;
    let router = app.router();
    let cookie = setup_and_login(&router).await;
    let id = create_template(&router, &cookie).await;
    let page = list(&router, &cookie, "/api/v1/templates?limit=1").await;
    assert_eq!(page["templates"].as_array().expect("templates").len(), 1);
    assert_eq!(page["templates"][0]["id"], id);
    assert!(
        page["next_cursor"].is_null(),
        "a full last page has no cursor"
    );
}

#[tokio::test]
async fn out016_subscription_cursor_counts_only_the_current_owner() {
    let app = TestApp::new().await;
    let router = app.router();
    let cookie = setup_and_login(&router).await;
    let template = create_template(&router, &cookie).await;
    let own = create_sub(&router, &cookie, &template, "owned-first").await;

    let other_credentials = r#"{"username":"other-admin","password":"TEST-other-password"}"#;
    let other_user =
        r#"{"username":"other-admin","password":"TEST-other-password","role":"admin"}"#;
    let created = router
        .clone()
        .oneshot(with_cookie(post_json("/api/v1/users", other_user), &cookie))
        .await
        .expect("create another owner");
    assert_eq!(created.status(), StatusCode::CREATED);
    let login = router
        .clone()
        .oneshot(post_json("/api/v1/auth/login", other_credentials))
        .await
        .expect("log in as other owner");
    assert_eq!(login.status(), StatusCode::OK);
    let other_cookie = extract_cookie(&login).expect("other session");
    create_sub(&router, &other_cookie, &template, "other-owned").await;

    let path = "/api/v1/subscriptions?limit=1";
    let first = list(&router, &cookie, path).await;
    assert_eq!(
        first["subscriptions"]
            .as_array()
            .expect("subscriptions")
            .len(),
        1
    );
    assert_eq!(first["subscriptions"][0]["id"], own["subscription"]["id"]);
    assert!(
        first["next_cursor"].is_null(),
        "a different owner must not extend the page"
    );

    let new = create_sub(&router, &cookie, &template, "owned-second").await;
    let id =
        |value: &serde_json::Value| value["subscription"]["id"].as_str().expect("id").to_owned();
    let mut owned = [id(&own), id(&new)];
    owned.sort_unstable();
    let first = list(&router, &cookie, path).await;
    assert_eq!(first["subscriptions"][0]["id"], owned[0]);
    assert_eq!(first["next_cursor"], owned[0]);
    let last = list(&router, &cookie, &format!("{path}&cursor={}", owned[0])).await;
    assert_eq!(last["subscriptions"][0]["id"], owned[1]);
    assert!(last["next_cursor"].is_null());

    let db_path = app._dir.path().join("test.db");
    let pool = sqlx::sqlite::SqlitePool::connect(&format!("sqlite://{}", db_path.display()))
        .await
        .expect("fixture database");
    sqlx::query("UPDATE subscriptions SET node_selection = X'FF' WHERE id = ?")
        .bind(&owned[1])
        .execute(&pool)
        .await
        .expect("make the later record unreadable");
    pool.close().await;

    let first = list(&router, &cookie, path).await;
    assert_eq!(first["subscriptions"][0]["id"], owned[0]);
    assert_eq!(first["next_cursor"], owned[0]);
    let unreadable = router
        .oneshot(with_cookie(
            get(&format!("{path}&cursor={}", owned[0])),
            &cookie,
        ))
        .await
        .expect("read the page with the bad record");
    assert_eq!(unreadable.status(), StatusCode::INTERNAL_SERVER_ERROR);
}
