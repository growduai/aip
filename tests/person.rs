//! Person create/list/show 集成测试（testing.md §4.1）。

use sqlx::SqlitePool;
use std::path::Path;
use vpeople::adapters::sqlite;
use vpeople::app::{open_workspace, person, workspace};

async fn setup(dir: &Path) -> SqlitePool {
    workspace::init(dir, false).await.unwrap();
    open_workspace(dir).await.unwrap()
}

fn people_root(dir: &Path) -> std::path::PathBuf {
    dir.join("people")
}

#[tokio::test]
async fn create_writes_row_and_projection() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;

    let p = person::create(&pool, &people_root(dir.path()), "Alice", "测试数字人")
        .await
        .unwrap();
    assert_eq!(p.display_name, "Alice");
    assert_eq!(p.current_branch, "main");

    let proj = dir
        .path()
        .join("people")
        .join(&p.person_id)
        .join("person.json");
    let body = std::fs::read_to_string(proj).unwrap();
    let v: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["person_id"], p.person_id.as_str());
    assert_eq!(v["current_branch"], "main");

    let got = person::get(&pool, &p.person_id).await.unwrap();
    assert_eq!(got.display_name, "Alice");
    pool.close().await;
}

#[tokio::test]
async fn duplicate_display_names_allowed_ids_unique() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let a = person::create(&pool, &people_root(dir.path()), "同名人", "")
        .await
        .unwrap();
    let b = person::create(&pool, &people_root(dir.path()), "同名人", "")
        .await
        .unwrap();
    assert_ne!(a.person_id, b.person_id);
    let all = person::list(&pool).await.unwrap();
    assert_eq!(all.len(), 2);
    pool.close().await;
}

#[tokio::test]
async fn show_missing_person_errors() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let err = person::get(&pool, "nope").await.unwrap_err();
    assert_eq!(err.code(), "E_PERSON_MISSING");
    assert_eq!(err.exit_code(), 3);
    pool.close().await;
}

#[tokio::test]
async fn empty_name_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let err = person::create(&pool, &people_root(dir.path()), "   ", "")
        .await
        .unwrap_err();
    assert_eq!(err.code(), "E_USAGE");
    assert_eq!(err.exit_code(), 2);
    pool.close().await;
}

#[tokio::test]
async fn projection_rebuildable_from_db() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let p = person::create(&pool, &people_root(dir.path()), "B", "")
        .await
        .unwrap();
    let proj = dir
        .path()
        .join("people")
        .join(&p.person_id)
        .join("person.json");
    std::fs::remove_file(&proj).unwrap();
    person::write_projection(&people_root(dir.path()), &p).unwrap();
    assert!(proj.exists());
    // sqlite adapter 已在切片 1 覆盖迁移；此处确保 list 仍从 DB 读取
    assert_eq!(sqlite::count(&pool, "people").await.unwrap(), 1);
    pool.close().await;
}
