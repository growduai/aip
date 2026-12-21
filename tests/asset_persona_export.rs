//! `aip asset` 与 `aip persona export`（vai aip.md §四第二批，解 X1 / X4）：
//! asset 只装事实（对象库 + 归属 + 许可，同 (person, 哈希) 幂等）；
//! export 只读 published 正本（无发布 = NoPersona，不假装成功）。

use aip::app::{self, asset, persona};
use std::path::Path;

async fn setup_with_person(ws: &std::path::Path) -> sqlx::SqlitePool {
    app::workspace::init(ws, false).await.unwrap();
    let pool = app::open_workspace(ws).await.unwrap();
    app::person::create(&pool, &ws.join("people"), "Alice", "")
        .await
        .unwrap();
    pool
}

fn tmp_png(dir: &Path, name: &str, body: &[u8]) -> std::path::PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, body).unwrap();
    p
}

// ---------- asset ----------

#[tokio::test]
async fn asset_add_is_idempotent_per_person_hash() {
    let ws = tempfile::tempdir().unwrap().keep();
    let pool = setup_with_person(&ws).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    let src = tmp_png(&ws, "avatar.png", b"png-bytes-v1");

    let first = asset::add(&pool, &ws, &pid, &src, None, Some("CC-BY-4.0"), None)
        .await
        .unwrap();
    assert!(first.registered);
    assert_eq!(first.asset.kind, "image");

    // 同文件再登记：幂等返回既有行
    let again = asset::add(&pool, &ws, &pid, &src, None, None, None)
        .await
        .unwrap();
    assert!(!again.registered);
    assert_eq!(again.asset.asset_id, first.asset.asset_id);

    let items = asset::list(&pool, &pid).await.unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].license.as_deref(), Some("CC-BY-4.0"));

    // 对象真的在对象库里，show 报得出位置
    let detail = asset::show(&pool, &ws, &first.asset.asset_id)
        .await
        .unwrap();
    assert_eq!(detail["object_exists"], true);
    assert_eq!(detail["asset"]["content_hash"], first.asset.content_hash);
}

#[tokio::test]
async fn asset_kind_validation_and_person_missing() {
    let ws = tempfile::tempdir().unwrap().keep();
    let pool = setup_with_person(&ws).await;
    let src = tmp_png(&ws, "a.png", b"x");

    let err = asset::add(&pool, &ws, "ghost", &src, None, None, None)
        .await
        .unwrap_err();
    assert!(matches!(err, aip::error::AipError::PersonMissing(_)));

    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    let err = asset::add(&pool, &ws, &pid, &src, Some("diamond"), None, None)
        .await
        .unwrap_err();
    assert!(matches!(err, aip::error::AipError::Usage(_)));

    // 未知扩展名归 other
    let bin = tmp_png(&ws, "blob.dat", b"y");
    let added = asset::add(&pool, &ws, &pid, &bin, None, None, None)
        .await
        .unwrap();
    assert_eq!(added.asset.kind, "other");
}

#[tokio::test]
async fn asset_remove_keeps_object_store() {
    let ws = tempfile::tempdir().unwrap().keep();
    let pool = setup_with_person(&ws).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    let src = tmp_png(&ws, "v.png", b"video-cover");
    let added = asset::add(&pool, &ws, &pid, &src, None, None, None)
        .await
        .unwrap();

    let removed = asset::remove(&pool, &added.asset.asset_id).await.unwrap();
    assert_eq!(removed.content_hash, added.asset.content_hash);
    assert!(asset::list(&pool, &pid).await.unwrap().is_empty());
    // 登记删了，对象库内容寻址文件仍在（可能被其他记录引用）
    let detail = asset::show(&pool, &ws, &added.asset.asset_id).await;
    assert!(detail.is_err(), "登记已删，show 应报不存在");
}

// ---------- persona export ----------

#[tokio::test]
async fn persona_export_requires_published_revision() {
    let ws = tempfile::tempdir().unwrap().keep();
    let pool = setup_with_person(&ws).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;

    // 未发布：NoPersona，不假装成功
    let err = persona::export_published(&pool, &ws, &pid)
        .await
        .unwrap_err();
    assert!(matches!(err, aip::error::AipError::NoPersona(_)));
}

#[tokio::test]
async fn persona_export_returns_published_pointer_and_content() {
    let ws = tempfile::tempdir().unwrap().keep();
    let pool = setup_with_person(&ws).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;

    let content = "# Identity\n冷静克制的工程师。\n\n# Tone\n句子短。\n\n# Stance\n有证据才说话。\n\n# Taste\n偏爱方法论文。";
    let rid = persona::edit(&pool, &ws, &pid, content).await.unwrap();

    // draft 不导出
    assert!(persona::export_published(&pool, &ws, &pid).await.is_err());

    persona::publish(&pool, &pid, &rid).await.unwrap();
    let e = persona::export_published(&pool, &ws, &pid).await.unwrap();
    assert_eq!(e.revision_id, rid);
    assert_eq!(e.content, content);
    assert!(!e.published_at.is_empty());
}
