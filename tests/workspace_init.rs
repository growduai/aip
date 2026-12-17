//! workspace init/status 集成测试（testing.md §4.1）。

use vpeople::app::workspace;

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
    assert!(dir.path().join("vpeople.sqlite").exists());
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
