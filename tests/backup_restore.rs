//! workspace backup/restore 集成测试（§4.6、FR-W1）。

use std::path::Path;

use aip::app::{self, backup, document, workspace};
use aip::error::AipError;

async fn setup(ws: &Path) -> sqlx::SqlitePool {
    app::workspace::init(ws, false).await.unwrap();
    let pool = app::open_workspace(ws).await.unwrap();
    app::person::create(&pool, &ws.join("people"), "Alice", "")
        .await
        .unwrap();
    pool
}

#[tokio::test]
async fn backup_manifest_covers_sqlite_and_files_with_hashes() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let corpus = ws.path().join("c");
    std::fs::create_dir_all(&corpus).unwrap();
    std::fs::write(corpus.join("doc.md"), "# 文档\n\n内容\n").unwrap();
    document::grant_add(
        &pool,
        &corpus,
        &["read".into()],
        &["md".into(), "txt".into()],
    )
    .await
    .unwrap();
    document::import(
        &pool,
        ws.path(),
        &app::person::list(&pool).await.unwrap().remove(0).person_id,
        &corpus.join("doc.md"),
    )
    .await
    .unwrap();

    let out = ws.path().join("backups");
    let m = backup::backup(ws.path(), &out, &pool).await.unwrap();
    let bdir = std::fs::read_dir(&out)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .find(|p| p.join("backup.json").exists())
        .expect("backup dir with manifest");
    assert!(m.files.iter().any(|f| f.path == "aip.backup.sqlite"));
    assert!(m.files.iter().any(|f| f.path.starts_with("objects/")));
    assert!(m.files.iter().any(|f| f.path.starts_with("config/")));
    // 每个清单条目的哈希都与实际文件一致（路径相对备份目录）
    for f in &m.files {
        let bytes = std::fs::read(bdir.join(&f.path)).unwrap();
        assert_eq!(aip::ids::sha256_hex(&bytes), f.sha256, "hash {}", f.path);
    }
    pool.close().await;
}

#[tokio::test]
async fn restore_roundtrip_recovers_person_knowledge_fts() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    let corpus = ws.path().join("c");
    std::fs::create_dir_all(&corpus).unwrap();
    std::fs::write(
        corpus.join("guide.md"),
        "# 规范\n\n纪要必须分节且带来源。\n",
    )
    .unwrap();
    document::grant_add(
        &pool,
        &corpus,
        &["read".into()],
        &["md".into(), "txt".into()],
    )
    .await
    .unwrap();
    document::import(&pool, ws.path(), &pid, &corpus.join("guide.md"))
        .await
        .unwrap();

    // 备份 → 恢复到全新工作区
    let out = ws.path().join("backups");
    backup::backup(ws.path(), &out, &pool).await.unwrap();
    let backup_dir = out.clone();
    let entries: Vec<_> = std::fs::read_dir(&backup_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.join("backup.json").exists())
        .collect();
    let bdir = entries.last().unwrap().clone();

    let ws2 = tempfile::tempdir().unwrap();
    app::workspace::init(ws2.path(), false).await.unwrap();
    let pool2 = app::open_workspace(ws2.path()).await.unwrap();
    let preview = backup::restore_prepare(&pool2, ws2.path(), &bdir)
        .await
        .unwrap();
    pool2.close().await;
    backup::restore_swap_in(&pool2, ws2.path(), &preview)
        .await
        .unwrap();

    // 恢复后（swap_in 会关闭传入的池——sqlite 文件已被换入）：重开连接验证
    let pool2 = app::open_workspace(ws2.path()).await.unwrap();
    let people = aip::app::person::list(&pool2).await.unwrap();
    assert_eq!(people.len(), 1);
    assert_eq!(people[0].display_name, "Alice");
    let hits = document::search(&pool2, &people[0].person_id, "纪要必须分节", 8)
        .await
        .unwrap();
    assert!(!hits.is_empty(), "恢复后 FTS 可检索");
    let st = workspace::status(ws2.path()).await.unwrap();
    assert!(st.initialized);
    pool.close().await;
    pool2.close().await;
}

#[tokio::test]
async fn tampered_backup_refused_before_any_write() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let out = ws.path().join("backups");
    backup::backup(ws.path(), &out, &pool).await.unwrap();

    // 篡改备份里的 sqlite
    let bdir = std::fs::read_dir(&out)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .find(|p| p.join("backup.json").exists())
        .unwrap();
    let dbf = bdir.join("aip.backup.sqlite");
    let mut bytes = std::fs::read(&dbf).unwrap();
    let mid = bytes.len() / 2;
    bytes[mid] ^= 0xff;
    std::fs::write(&dbf, &bytes).unwrap();

    // 恢复到一个已初始化的新工作区：哈希不符 → 拒绝（不动任何现有数据）
    let ws2 = tempfile::tempdir().unwrap();
    app::workspace::init(ws2.path(), false).await.unwrap();
    let pool2 = app::open_workspace(ws2.path()).await.unwrap();
    let before = std::fs::read(ws2.path().join("aip.sqlite")).unwrap();
    let err = backup::restore_prepare(&pool2, ws2.path(), &bdir)
        .await
        .unwrap_err();
    assert_eq!(err.code(), "E_POLICY_DENIED");
    assert_eq!(
        std::fs::read(ws2.path().join("aip.sqlite")).unwrap(),
        before,
        "拒绝时不得改动现有工作区"
    );
    pool.close().await;
    pool2.close().await;
}

#[tokio::test]
async fn schema_guard_refuses_newer_backup() {
    // 伪造 manifest 声明高 schema 版本（哈希一致）→ schema 门拒绝
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let out = ws.path().join("backups");
    backup::backup(ws.path(), &out, &pool).await.unwrap();
    let bdir = std::fs::read_dir(&out)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .find(|p| p.join("backup.json").exists())
        .unwrap();
    let mp = bdir.join("backup.json");
    let mut v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&mp).unwrap()).unwrap();
    v["schema_version"] = serde_json::json!(9999);
    // 重算 manifest 自身哈希需同步改 files？manifest 不在 files 里校验自身，直接改版本即可触发 schema 门
    std::fs::write(&mp, serde_json::to_string_pretty(&v).unwrap()).unwrap();

    let ws2 = tempfile::tempdir().unwrap();
    app::workspace::init(ws2.path(), false).await.unwrap();
    let pool2 = app::open_workspace(ws2.path()).await.unwrap();
    eprintln!("[dbg] bdir={}", bdir.display());
    eprintln!(
        "[dbg] manifest exists: {}",
        bdir.join("backup.json").exists()
    );
    eprintln!(
        "[dbg] sqlite exists: {}",
        bdir.join("aip.backup.sqlite").exists()
    );
    let err = backup::restore_prepare(&pool2, ws2.path(), &bdir)
        .await
        .unwrap_err();
    assert!(
        err.to_string().contains("高于当前程序"),
        "schema 门拒绝，实际：{err}"
    );
    pool.close().await;
    pool2.close().await;
}

#[allow(unused)]
fn _e(_: &AipError) {}

#[tokio::test]
async fn repeated_restore_preserves_backup_and_displaced_task_files() {
    let ws = tempfile::tempdir().unwrap();
    let root = ws.path();
    let pool = setup(root).await;
    let rel = "staging/tasks/course/step/out/script.md";
    let script = root.join(rel);
    std::fs::create_dir_all(script.parent().unwrap()).unwrap();
    std::fs::write(&script, "原稿").unwrap();
    let out = tempfile::tempdir().unwrap();
    backup::backup(root, out.path(), &pool).await.unwrap();
    let dir = std::fs::read_dir(out.path())
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let original = std::fs::read(dir.join("aip.backup.sqlite")).unwrap();
    std::fs::write(&script, "新增内容").unwrap();
    let preview = backup::restore_prepare(&pool, root, &dir).await.unwrap();
    assert_eq!(std::fs::read_to_string(&script).unwrap(), "新增内容");
    backup::restore_swap_in(&pool, root, &preview)
        .await
        .unwrap();
    assert_eq!(std::fs::read_to_string(&script).unwrap(), "原稿");
    assert!(std::fs::read_dir(root.join("backups"))
        .unwrap()
        .flatten()
        .any(|e| std::fs::read_to_string(e.path().join(rel)).as_deref().ok() == Some("新增内容")));
    let pool = app::open_workspace(root).await.unwrap();
    let again = backup::restore_prepare(&pool, root, &dir).await.unwrap();
    assert_eq!(std::fs::read_to_string(again.join(rel)).unwrap(), "原稿");
    assert_eq!(
        std::fs::read(dir.join("aip.backup.sqlite")).unwrap(),
        original
    );
    pool.close().await;
}

#[tokio::test]
async fn cli_reuses_one_verified_backup_twice() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let out = tempfile::tempdir().unwrap();
    backup::backup(ws.path(), out.path(), &pool).await.unwrap();
    pool.close().await;
    let dir = std::fs::read_dir(out.path())
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    for _ in 0..2 {
        let res = std::process::Command::new(env!("CARGO_BIN_EXE_aip"))
            .arg("--workspace")
            .arg(ws.path())
            .args(["workspace", "restore", "--yes"])
            .arg(&dir)
            .output()
            .unwrap();
        assert!(res.status.success(), "{res:?}");
    }
}

#[tokio::test]
async fn broken_goal_history_rejected_before_swap() {
    let ws = tempfile::tempdir().unwrap();
    let root = ws.path();
    let pool = setup(root).await;
    let source = root.join("input");
    std::fs::write(&source, "test").unwrap();
    let mut g = app::goal::create(
        &pool,
        "Alice",
        serde_json::from_value(
            serde_json::json!({"objective":"test","targets":[{"kind":"document"}]}),
        )
        .unwrap(),
        &source,
    )
    .await
    .unwrap();
    g.schedule(&pool, 60, 3).await.unwrap();
    let out = tempfile::tempdir().unwrap();
    backup::backup(root, out.path(), &pool).await.unwrap();
    let dir = std::fs::read_dir(out.path())
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let preview = backup::restore_prepare(&pool, root, &dir).await.unwrap();
    let staged = aip::adapters::sqlite::connect(&preview.join("aip.backup.sqlite"), false)
        .await
        .unwrap();
    sqlx::query("DELETE FROM goal_events")
        .execute(&staged)
        .await
        .unwrap();
    staged.close().await;
    assert!(backup::restore_swap_in(&pool, root, &preview)
        .await
        .is_err());
    assert_eq!(g.events(&pool).await.unwrap().len(), 2);
    let preview = backup::restore_prepare(&pool, root, &dir).await.unwrap();
    backup::restore_swap_in(&pool, root, &preview)
        .await
        .unwrap();
    let pool = app::open_workspace(root).await.unwrap();
    assert_eq!(
        app::goal::load(&pool, "Alice", &g.id)
            .await
            .unwrap()
            .schedule
            .unwrap()
            .remaining,
        3
    );
}

#[tokio::test]
async fn journal_resumes_after_partial_swap() {
    let ws = tempfile::tempdir().unwrap();
    let root = ws.path();
    let pool = setup(root).await;
    let out = tempfile::tempdir().unwrap();
    backup::backup(root, out.path(), &pool).await.unwrap();
    let dir = std::fs::read_dir(out.path())
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let preview = backup::restore_prepare(&pool, root, &dir).await.unwrap();
    pool.close().await;
    for name in ["config", "objects", "people", "staging/tasks"] {
        std::fs::create_dir_all(preview.join(name)).unwrap();
    }
    let key = preview
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .strip_prefix("restore-")
        .unwrap();
    std::fs::write(root.join(".restore-pending"), key).unwrap();
    let old = root.join(format!("backups/pre-restore-{key}"));
    std::fs::create_dir_all(&old).unwrap();
    std::fs::rename(root.join("people"), old.join("people")).unwrap();
    let pool = app::open_workspace(root).await.unwrap();
    assert_eq!(app::person::list(&pool).await.unwrap().len(), 1);
    assert!(old.join("restore-complete").exists());
    assert!(root.join("people").is_dir());
}

#[tokio::test]
async fn protected_upgrade_preserves_old_database_and_restores_person() {
    let ws = tempfile::tempdir().unwrap();
    let root = ws.path();
    aip::core::workspace::ensure_dirs(root).unwrap();
    let pool = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new()
            .filename(aip::core::workspace::db_path(root))
            .create_if_missing(true),
    )
    .await
    .unwrap();
    let mut old = sqlx::migrate!("./migrations");
    old.migrations.to_mut().retain(|step| step.version <= 41);
    old.run(&pool).await.unwrap();
    app::person::create(&pool, &root.join("people"), "Alice", "")
        .await
        .unwrap();
    let person = app::person::list(&pool).await.unwrap().remove(0).person_id;
    let out = root.join("upgrade-backups");
    std::fs::write(&out, "blocked").unwrap();
    assert!(app::open_workspace_with_backup(root).await.is_err());
    assert!(sqlx::query("SELECT model_ref FROM runs")
        .execute(&pool)
        .await
        .is_err());
    pool.close().await;
    std::fs::remove_file(&out).unwrap();
    for _ in 0..2 {
        let upgraded = app::open_workspace_with_backup(root).await.unwrap();
        sqlx::query("SELECT model_ref FROM runs")
            .execute(&upgraded)
            .await
            .unwrap();
        upgraded.close().await;
    }
    let mut entries = std::fs::read_dir(out).unwrap();
    let dir = entries.next().unwrap().unwrap().path();
    assert!(entries.next().is_none());
    let target = tempfile::tempdir().unwrap();
    workspace::init(target.path(), false).await.unwrap();
    let pool = app::open_workspace(target.path()).await.unwrap();
    let preview = backup::restore_prepare(&pool, target.path(), &dir)
        .await
        .unwrap();
    pool.close().await;
    backup::restore_swap_in(&pool, target.path(), &preview)
        .await
        .unwrap();
    let restored = app::open_workspace_with_backup(target.path())
        .await
        .unwrap();
    assert_eq!(
        app::person::list(&restored).await.unwrap()[0].person_id,
        person
    );
}

#[tokio::test]
async fn protected_upgrade_refuses_unknown_or_modified_history() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    for stmt in ["UPDATE _sqlx_migrations SET version=999999 WHERE version=(SELECT MAX(version) FROM _sqlx_migrations)",
                 "UPDATE _sqlx_migrations SET checksum=x'00'"] {
        sqlx::query(stmt).execute(&pool).await.unwrap();
        assert!(matches!(app::open_workspace_with_backup(ws.path()).await, Err(AipError::Conflict(_))));
        assert!(!ws.path().join("upgrade-backups").exists());
    }
}
