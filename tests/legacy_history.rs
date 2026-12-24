use aip::{app, ids};
use serde_json::json;
use std::fs;

#[tokio::test]
async fn imports_verified_history_without_advancing_or_approving() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let ws = root.join("copy");
    app::workspace::init(&ws, false).await.unwrap();
    let pool = app::open_workspace(&ws).await.unwrap();
    let person = app::person::create(&pool, &ws.join("people"), "Teacher", "fixture")
        .await
        .unwrap();
    let runs = root.join("runs");
    let dir = runs.join("one");
    fs::create_dir_all(&dir).unwrap();
    let queue = root.join("queue.json");
    fs::write(
        &queue,
        json!([{"collection":"math","id":"a"},{"collection":"math","id":"b"}]).to_string(),
    )
    .unwrap();
    let progress = root.join("progress.json");
    fs::write(dir.join("article.md"), "fixture").unwrap();
    fs::write(dir.join("catalog.json"), "[]").unwrap();
    let manifest=json!({"schema_version":2,"run_id":"one","status":"local_preview","user":"test","instance":"course",
        "task":{"collection":"math","document":"a","variant":"short","include_video":false},
        "article":"article.md","stages":["catalog","article"],"checksums":{"article.md":ids::sha256_hex(b"fixture"),"catalog.json":ids::sha256_hex(b"[]")}}).to_string();
    let hash = ids::sha256_hex(manifest.as_bytes());
    fs::write(dir.join("manifest.json"), &manifest).unwrap();
    fs::write(
        dir.join("run.json"),
        r#"{"run_id":"one","status":"local_preview"}"#,
    )
    .unwrap();
    let review =
        json!({"revision":hash,"product":"article","reviewer":"fixture","decision":"approved"});
    fs::write(
        dir.join("product-reviews.json"),
        json!([review]).to_string(),
    )
    .unwrap();
    let advance =
        json!({"action":"advance","before":null,"after":"a","run_id":"one","revision":hash});
    fs::write(
        &progress,
        json!({"after":"a","history":[advance]}).to_string(),
    )
    .unwrap();
    let import =
        |apply| app::legacy::import(&pool, &person.person_id, &progress, &runs, &queue, apply);
    let report = import(false).await.unwrap();
    assert_eq!(report["legacy_next"], "b");
    assert_eq!(report["current_next"], "a");
    assert_eq!(import(true).await.unwrap()["inserted"], true);
    assert_eq!(import(true).await.unwrap()["inserted"], false);
    let rollback = json!({"action":"rollback","run_id":"one","before":"a","after":null});
    fs::write(
        &progress,
        json!({"after":null,"history":[advance,rollback]}).to_string(),
    )
    .unwrap();
    assert_eq!(import(false).await.unwrap()["matches"], true);
    fs::write(dir.join("article.md"), "edited").unwrap();
    assert!(import(true).await.is_err());
    fs::write(dir.join("article.md"), "fixture").unwrap();
    let returned =
        json!({"revision":hash,"product":"article","reviewer":"fixture","decision":"returned"});
    fs::write(
        dir.join("product-reviews.json"),
        json!([review, returned]).to_string(),
    )
    .unwrap();
    assert!(import(true).await.is_err());
    assert_eq!(
        fs::read_to_string(dir.join("manifest.json")).unwrap(),
        manifest
    );
    let counts: (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM legacy_history),(SELECT count(*) FROM reviewed_drafts)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(counts, (1, 0));
    pool.close().await;
}
