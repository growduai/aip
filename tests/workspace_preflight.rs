use aip::app::{preflight, workspace};
use std::{fs, path::Path};

fn write_legacy(root: &Path, workspace: &Path, person: &str, revision: &str) -> std::path::PathBuf {
    let content = root.join("course");
    fs::create_dir_all(content.join("docs")).unwrap();
    fs::create_dir_all(content.join("data/knowledge")).unwrap();
    fs::write(content.join("docs/lesson.md"), "中性测试课程").unwrap();
    fs::write(
        root.join("task.toml"),
        "collection=\"math\"\nvariant=\"short\"\ninclude_video=false\n",
    )
    .unwrap();
    fs::write(
        root.join("progress.toml"),
        "[blog.postgresql.short]\nafter=\"intro\"\n",
    )
    .unwrap();
    fs::write(root.join("identity.json"), serde_json::json!({
        "user":"teacher", "person":"teacher", "aip":{"person_id":person,"person_revision":revision,"workspace":"aip"}
    }).to_string()).unwrap();
    let config = root.join("workspace.toml");
    fs::write(
        &config,
        r#"
[content]
id="education"
root="course"
docs="docs"
knowledge="data/knowledge"
adapter="markdown"
[user]
identity="identity.json"
[workflow]
task="task.toml"
progress="progress.toml"
"#,
    )
    .unwrap();
    let _ = workspace;
    config
}

#[tokio::test]
async fn preflight_accepts_nested_progress_and_never_changes_legacy_files() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("aip");
    workspace::init(&target, false).await.unwrap();
    let pool = aip::app::open_workspace(&target).await.unwrap();
    let person = aip::app::person::create(&pool, &target.join("people"), "teacher", "测试人物")
        .await
        .unwrap();
    let commit_id =
        aip::core::timeline::commit(&pool, &target, &person.person_id, "main", "fixture", "user")
            .await
            .unwrap();
    pool.close().await;
    let legacy = write_legacy(dir.path(), &target, &person.person_id, &commit_id);
    let before = fs::read_dir(dir.path())
        .unwrap()
        .map(|e| {
            let p = e.unwrap().path();
            (
                p.clone(),
                if p.is_file() {
                    fs::read(p).unwrap()
                } else {
                    vec![]
                },
            )
        })
        .collect::<Vec<_>>();
    let report = preflight::preflight(&target, Some(&legacy)).await.unwrap();
    assert!(report.ready, "{:#?}", report.checks);
    assert!(report
        .checks
        .iter()
        .any(|c| c.name == "progress_file" && c.ok));
    assert!(report
        .legacy
        .as_ref()
        .unwrap()
        .to_string()
        .replace("\\\\", "/")
        .replace('\\', "/")
        .contains("course/docs"));
    let after = fs::read_dir(dir.path())
        .unwrap()
        .map(|e| {
            let p = e.unwrap().path();
            (
                p.clone(),
                if p.is_file() {
                    fs::read(p).unwrap()
                } else {
                    vec![]
                },
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(before, after);
}

#[tokio::test]
async fn preflight_rejects_bad_revision_binding_and_local_overlay_unknown_key() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("aip");
    workspace::init(&target, false).await.unwrap();
    let pool = aip::app::open_workspace(&target).await.unwrap();
    let person = aip::app::person::create(&pool, &target.join("people"), "teacher", "测试人物")
        .await
        .unwrap();
    pool.close().await;
    let legacy = write_legacy(dir.path(), &target, &person.person_id, "missing-revision");
    let report = preflight::preflight(&target, Some(&legacy)).await.unwrap();
    assert!(!report.ready);
    assert!(report
        .checks
        .iter()
        .any(|c| c.name == "person_revision_binding" && !c.ok));
    fs::write(
        legacy.with_file_name("local.toml"),
        "[content]\nunknown=\"x\"\n",
    )
    .unwrap();
    let report = preflight::preflight(&target, Some(&legacy)).await.unwrap();
    assert!(report
        .checks
        .iter()
        .any(|c| c.name == "legacy_config" && !c.ok));
}
