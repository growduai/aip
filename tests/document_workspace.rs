//! M1 文档工作区集成测试（testing.md §4.3/§8 + E2E-04 基础）。

use std::path::Path;

use aip::app::{self, document};

async fn setup(dir: &Path) -> sqlx::SqlitePool {
    app::workspace::init(dir, false).await.unwrap();
    let pool = app::open_workspace(dir).await.unwrap();
    app::person::create(&pool, &dir.join("people"), "Alice", "")
        .await
        .unwrap();
    pool
}

fn make_corpus(ws_dir: &std::path::Path) -> PathBuf {
    let corpus = ws_dir.join("corpus");
    std::fs::create_dir_all(&corpus).unwrap();
    std::fs::write(
        corpus.join("meeting-1201.md"),
        "# 决策会议\n\n本次会议确认了发布日期。\n\n## 行动项\n\n张三负责发布公告。\n",
    )
    .unwrap();
    std::fs::write(
        corpus.join("style.txt"),
        "规范一：决策与讨论分开。\n\n规范二：无负责人写待确认。\n",
    )
    .unwrap();
    corpus
}

#[allow(unused_imports)]
use std::path::PathBuf;

#[tokio::test]
async fn grant_import_search_roundtrip() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let corpus = make_corpus(ws.path());

    let g = document::grant_add(
        &pool,
        &corpus,
        &["read".to_string()],
        &["md".to_string(), "txt".to_string()],
    )
    .await
    .unwrap();
    assert!(g.grant_id.starts_with("grant-"));

    let person = app::person::list(&pool).await.unwrap().remove(0);
    let o = document::import(
        &pool,
        ws.path(),
        &person.person_id,
        &corpus.join("meeting-1201.md"),
    )
    .await
    .unwrap();
    let _ = &corpus;
    assert_eq!(o.revision, 1);
    assert!(o.blocks >= 4, "标题+段落+小节+段落，实际 {}", o.blocks);
    assert!(o.chunks >= 3);

    // 文档列表与块读取
    let docs = document::doc_list(&pool, &person.person_id).await.unwrap();
    assert_eq!(docs.len(), 1);
    assert_eq!(docs[0].rel_path, "meeting-1201.md");
    let blocks = document::doc_blocks(&pool, ws.path(), &person.person_id, &o.document_id, None)
        .await
        .unwrap();
    assert!(blocks
        .iter()
        .any(|b| b.kind == "heading" && b.text == "决策会议"));

    // FTS5 trigram 中文检索命中并带 span
    let hits = document::search(&pool, &person.person_id, "发布日期", 8)
        .await
        .unwrap();
    assert!(!hits.is_empty(), "中文 trigram 检索应命中");
    assert!(hits[0].span_end > hits[0].span_start);

    // <3 字符 LIKE 回退
    let short = document::search(&pool, &person.person_id, "张", 8)
        .await
        .unwrap();
    assert!(!short.is_empty());

    // Person 隔离（INV-01）
    app::person::create(&pool, &ws.path().join("people"), "Bob", "")
        .await
        .unwrap();
    let bob = app::person::resolve(&pool, "Bob").await.unwrap();
    let bob_hits = document::search(&pool, &bob.person_id, "发布日期", 8)
        .await
        .unwrap();
    assert!(bob_hits.is_empty(), "Person B 不能看到 Person A 的知识");
    pool.close().await;
}

#[tokio::test]
async fn import_outside_grant_rejected() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let person = app::person::list(&pool).await.unwrap().remove(0);
    // 未授权任何目录
    let err = document::import(
        &pool,
        ws.path(),
        &person.person_id,
        Path::new("/etc/hostname"),
    )
    .await
    .unwrap_err();
    assert_eq!(err.code(), "E_PATH_ESCAPED");
    pool.close().await;
}

#[tokio::test]
async fn unsupported_format_rejected_explicitly() {
    let ws = tempfile::tempdir().unwrap();
    let corpus = ws.path().join("c");
    std::fs::create_dir_all(&corpus).unwrap();
    std::fs::write(corpus.join("x.docx"), "binary").unwrap();
    let pool = setup(ws.path()).await;
    document::grant_add(
        &pool,
        &corpus,
        &["read".to_string()],
        &["md".into(), "txt".into()],
    )
    .await
    .unwrap();
    let person = app::person::list(&pool).await.unwrap().remove(0);
    let err = document::import(&pool, ws.path(), &person.person_id, &corpus.join("x.docx"))
        .await
        .unwrap_err();
    assert_eq!(err.code(), "E_FORMAT_NOT_ALLOWED");
    pool.close().await;
}

#[tokio::test]
async fn revoke_blocks_further_imports() {
    let ws = tempfile::tempdir().unwrap();
    let corpus = ws.path().join("c");
    std::fs::create_dir_all(&corpus).unwrap();
    std::fs::write(corpus.join("a.md"), "# A\n\n内容\n").unwrap();
    let pool = setup(ws.path()).await;
    let g = document::grant_add(
        &pool,
        &corpus,
        &["read".into()],
        &["md".into(), "txt".into()],
    )
    .await
    .unwrap();
    document::grant_revoke(&pool, &g.grant_id).await.unwrap();
    let person = app::person::list(&pool).await.unwrap().remove(0);
    let err = document::import(&pool, ws.path(), &person.person_id, &corpus.join("a.md"))
        .await
        .unwrap_err();
    assert_eq!(err.code(), "E_PATH_ESCAPED");
    pool.close().await;
}

// Windows 默认无创建符号链接权限，仅 Unix 运行。
#[cfg(unix)]
#[tokio::test]
async fn symlink_escape_rejected_on_import() {
    let ws = tempfile::tempdir().unwrap();
    let corpus = ws.path().join("c");
    std::fs::create_dir_all(&corpus).unwrap();
    let outside = tempfile::tempdir().unwrap();
    let secret = outside.path().join("s.md");
    std::fs::write(&secret, "# 机密\n\n内容\n").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&secret, corpus.join("leak.md")).unwrap();
    let pool = setup(ws.path()).await;
    document::grant_add(
        &pool,
        &corpus,
        &["read".into()],
        &["md".into(), "txt".into()],
    )
    .await
    .unwrap();
    let person = app::person::list(&pool).await.unwrap().remove(0);
    let res = document::import(&pool, ws.path(), &person.person_id, &corpus.join("leak.md")).await;
    // symlink 的 realpath 在授权外：拒绝（INV-07 路径面）
    assert!(res.is_err(), "symlink 逃逸必须被拒");
    pool.close().await;
}

#[tokio::test]
async fn chat_recovers_legacy_tables_without_rewriting_saved_blocks() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let corpus = make_corpus(ws.path());
    let path = corpus.join("table.md");
    std::fs::write(&path, "# Sources\n\n| file |\n| --- |\n| `main.c:42` |\n").unwrap();
    document::grant_add(&pool, &corpus, &["read".into()], &["md".into()])
        .await
        .unwrap();
    let person = app::person::list(&pool).await.unwrap().remove(0).person_id;
    let doc = document::import(&pool, ws.path(), &person, &path)
        .await
        .unwrap()
        .document_id;
    let legacy = document::import(&pool, ws.path(), &person, &corpus.join("meeting-1201.md"))
        .await
        .unwrap();
    sqlx::query("UPDATE document_revisions SET parse_version='md@1', blocks_hash=(SELECT blocks_hash FROM document_revisions WHERE document_id=?) WHERE document_id=?")
        .bind(legacy.document_id).bind(&doc).execute(&pool).await.unwrap();
    let view = document::reading_blocks(&pool, ws.path(), &person, &doc, 1)
        .await
        .unwrap();
    assert!(view.iter().any(|b| b.text.contains("main.c:42")));
    let saved = document::doc_blocks(&pool, ws.path(), &person, &doc, Some(1))
        .await
        .unwrap();
    assert!(saved.iter().all(|b| !b.text.contains("main.c:42")));
}
