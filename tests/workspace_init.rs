//! workspace init/status 集成测试（testing.md §4.1）。

use aip::app::workspace;

#[tokio::test]
async fn init_creates_tree_schema_and_config() {
    let dir = tempfile::tempdir().unwrap();
    let out = workspace::init(dir.path(), false).await.unwrap();
    assert!(out.schema_version >= 1, "migrations applied");
    assert!(!out.adopted);
    for d in [
        "config", "people", "objects", "staging", "backups", "exports", "models",
    ] {
        assert!(dir.path().join(d).is_dir(), "missing dir {d}");
    }
    assert!(dir.path().join("aip.sqlite").exists());
    assert!(dir.path().join("config/workspace.json").exists());
    assert!(dir.path().join("config/models.json").exists());

    let st = workspace::status(dir.path()).await.unwrap();
    assert!(st.initialized);
    assert!(st.schema_version.unwrap_or(0) >= 1);
    assert_eq!(st.people_count, Some(0));
    assert!(st.missing_dirs.is_empty());
}

#[tokio::test]
async fn double_init_refuses_and_preserves_data() {
    let dir = tempfile::tempdir().unwrap();
    workspace::init(dir.path(), false).await.unwrap();
    let err = workspace::init(dir.path(), false).await.unwrap_err();
    assert_eq!(err.code(), "E_WORKSPACE_EXISTS");
    // 数据未破坏
    let st = workspace::status(dir.path()).await.unwrap();
    assert_eq!(st.people_count, Some(0));
}

#[tokio::test]
async fn adopt_repairs_missing_dirs_without_touching_config() {
    let dir = tempfile::tempdir().unwrap();
    workspace::init(dir.path(), false).await.unwrap();
    std::fs::remove_dir_all(dir.path().join("exports")).unwrap();
    let before = std::fs::read_to_string(dir.path().join("config/workspace.json")).unwrap();

    let out = workspace::init(dir.path(), true).await.unwrap();
    assert!(out.adopted);
    assert!(dir.path().join("exports").is_dir());
    let after = std::fs::read_to_string(dir.path().join("config/workspace.json")).unwrap();
    assert_eq!(before, after, "adopt 不得覆盖配置");
}

#[tokio::test]
async fn status_uninitialized_workspace_errors() {
    let dir = tempfile::tempdir().unwrap();
    let err = workspace::status(dir.path()).await.unwrap_err();
    assert_eq!(err.code(), "E_WORKSPACE_MISSING");
    assert_eq!(err.exit_code(), 3);
}

/// rebuild-fts：FTS 残留行（归档/清理文档后）以 chunks 为准重建归位。
#[tokio::test]
async fn rebuild_fts_restores_consistency() {
    let dir = tempfile::tempdir().unwrap();
    aip::app::workspace::init(dir.path(), false).await.unwrap();
    let pool = aip::app::open_workspace(dir.path()).await.unwrap();

    // 造 2 行真实 chunks + 1 行 FTS 残留（chunk 已不存在）
    sqlx::query("INSERT INTO knowledge_chunks (person_id, source_id, source_revision, chunk_id, ordinal, span_start, span_end, heading_path, text) VALUES ('p1','d1',1,'c1',0,0,10,'','# 片段一')")
        .execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO knowledge_chunks (person_id, source_id, source_revision, chunk_id, ordinal, span_start, span_end, heading_path, text) VALUES ('p1','d1',1,'c2',1,10,20,'','# 片段二')")
        .execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO knowledge_fts (text, person_id, source_id, source_revision, chunk_id) VALUES ('陈旧残留','p1','ghost',1,'g1')")
        .execute(&pool).await.unwrap();

    let (before, inserted) = aip::app::workspace::rebuild_fts(&pool).await.unwrap();
    assert_eq!(before, 1, "重建前含 1 行残留");
    assert_eq!(inserted, 2, "按 chunks 重灌 2 行");
    let (fts,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM knowledge_fts")
        .fetch_one(&pool)
        .await
        .unwrap();
    let (chunks,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM knowledge_chunks")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(fts, chunks, "重建后 FTS↔chunks 一致");
    // 残留行不再可检索
    let hits: Vec<(String,)> =
        sqlx::query_as("SELECT chunk_id FROM knowledge_chunks WHERE text LIKE '%陈旧残留%'")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert!(hits.is_empty(), "残留 chunk 已不存在");
    pool.close().await;
}
