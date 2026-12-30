//! 制作失败后看得见真实原因（testing.md §4.5 断点恢复）。
//!
//! **为什么**：任务失败后 `task::run` 只让 `Planned`/`Paused`/`Running` 再跑，
//! `production resume` 于是先报「任务状态 Failed 不可运行」——
//! 真实原因（缺字体、缺能力、缺素材）藏在那句话后面，修因的人看不到该修什么。
//!
//! **阶段从哪来**：制作记录不再写死阶段——流水线由能力清单声明，
//! 所以这里先装一个只声明流水线的替身能力，阶段 id 与操作都从它的清单来。

use std::path::Path;

use aip::app::task::StepSpec;
use aip::app::{self, capability, production, task};

async fn setup(ws_dir: &Path) -> sqlx::SqlitePool {
    app::workspace::init(ws_dir, false).await.unwrap();
    let pool = app::open_workspace(ws_dir).await.unwrap();
    app::person::create(&pool, &ws_dir.join("people"), "Alice", "")
        .await
        .unwrap();
    pool
}

/// 装一个只声明流水线的替身能力：阶段顺序与操作由清单说了算。
fn install_pipeline_capability(ws: &Path) -> capability::InstalledCapability {
    let dir = ws.join("extensions/demo");
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    let entry = dir.join("bin/demo");
    std::fs::write(&entry, "#!/bin/sh\ncat > /dev/null\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&entry).unwrap().permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&entry, perms).unwrap();
    }
    std::fs::write(
        dir.join("capability.toml"),
        "id=\"demo\"\nversion=\"0.2.0\"\nprotocol=1\nentry=\"bin/demo\"\n\
         operations=[\"script.propose\"]\npermissions=[\"input.read\",\"output.write\"]\n\
         [operation_specs.\"script.propose\"]\ntitle=\"候选\"\nreview=true\n\
         [pipelines.\"demo-flow\"]\nstages=[{id=\"draft\",operation=\"script.propose\",review=true}]\n",
    )
    .unwrap();
    capability::load(&dir).unwrap()
}

/// 造一个必然失败的任务：工具步骤指向没装的能力。
async fn failing_task(pool: &sqlx::SqlitePool, ws: &Path, pid: &str) -> String {
    let id = task::create(
        pool,
        pid,
        "渲染任务",
        "渲染成片",
        &[StepSpec {
            kind: "tool".into(),
            name: Some("没有安装的能力".into()),
            content: Some(r#"{"operation":"video.render"}"#.into()),
        }],
    )
    .await
    .unwrap();
    let state = task::run(pool, ws, &id).await.unwrap();
    assert_eq!(state, "Failed");
    id
}

async fn insert_production(pool: &sqlx::SqlitePool, pid: &str, task_id: Option<&str>) {
    let now = aip::ids::now_iso();
    sqlx::query(
        "INSERT INTO productions(production_id,person_id,title,source_name,source_sha256,\
         pipeline,capability,stage,status,created_at,updated_at) VALUES(?,?,?,?,?,?,?,?,?,?,?)",
    )
    .bind("prod-1")
    .bind(pid)
    .bind("制作一")
    .bind("来源.md")
    .bind("0".repeat(64))
    .bind("demo-flow")
    .bind("demo")
    .bind("draft")
    .bind("active")
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO production_stages(production_id,stage_id,ordinal,operation,task_id,state,updated_at) \
         VALUES('prod-1','draft',0,'script.propose',?,'running',?)",
    )
    .bind(task_id)
    .bind(&now)
    .execute(pool)
    .await
    .unwrap();
}

#[tokio::test]
async fn resume_reports_why_the_task_failed() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let installed = install_pipeline_capability(ws.path());
    capability::install(&pool, &installed).await.unwrap();
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    activate(&pool, &pid, "demo").await;
    let task_id = failing_task(&pool, ws.path(), &pid).await;
    insert_production(&pool, &pid, Some(&task_id)).await;

    let value = production::resume(&pool, ws.path(), "Alice", "prod-1", None, None)
        .await
        .unwrap();
    let blocked = &value["blocked"];
    assert_eq!(blocked["task_state"], "Failed");
    // 真实原因在，不再被「任务状态 Failed 不可运行」盖住
    let reason = blocked["stop_reason"].as_str().unwrap_or_default();
    assert!(!reason.is_empty(), "失败原因不能为空");
    assert!(
        !reason.contains("不可运行"),
        "不该再出现「不可运行」这种挡路话：{reason}"
    );
    assert_eq!(blocked["failed_step"]["status"], "failed");
    assert!(
        value["next_action"]
            .as_str()
            .unwrap_or_default()
            .contains("修因"),
        "要给出去哪一步的下一步动作"
    );
}

#[tokio::test]
async fn resume_of_running_task_still_runs_it() {
    // 不能把「能跑的任务」也挡下来：只有失败与待人工才带出原因。
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let installed = install_pipeline_capability(ws.path());
    capability::install(&pool, &installed).await.unwrap();
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    activate(&pool, &pid, "demo").await;
    let task_id = task::create(
        &pool,
        &pid,
        "口播任务",
        "起草口播",
        &[StepSpec {
            kind: "draft".into(),
            name: Some("草稿".into()),
            content: Some("# 草稿\n\n内容\n".into()),
        }],
    )
    .await
    .unwrap();
    insert_production(&pool, &pid, Some(&task_id)).await;

    let value = production::resume(&pool, ws.path(), "Alice", "prod-1", None, None)
        .await
        .unwrap();
    assert!(
        value.get("blocked").is_none(),
        "可运行的任务不该被当成受阻：{value}"
    );
}

/// 阶段顺序来自清单：换一条流水线，宿主要跟着走同一条路。
#[tokio::test]
async fn stage_order_comes_from_the_manifest() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let installed = install_pipeline_capability(ws.path());
    capability::install(&pool, &installed).await.unwrap();
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    activate(&pool, &pid, "demo").await;
    insert_production(&pool, &pid, None).await;

    let pipelines = app::pipeline::list(&pool).await.unwrap();
    assert_eq!(pipelines.len(), 1);
    assert_eq!(pipelines[0].name, "demo-flow");
    assert_eq!(pipelines[0].capability, "demo");
    assert_eq!(pipelines[0].stages.len(), 1);
    assert_eq!(pipelines[0].stages[0].id, "draft");
    assert_eq!(pipelines[0].stages[0].operation, "script.propose");
    assert!(pipelines[0].stages[0].review);
    let _ = pid;
}

async fn activate(pool: &sqlx::SqlitePool, pid: &str, id: &str) {
    capability::set_enabled(pool, id, true).await.unwrap();
    for perm in ["input.read", "output.write"] {
        capability::grant_installed(pool, id, perm, "user")
            .await
            .unwrap();
    }
    capability::set_person(pool, pid, id, true).await.unwrap();
}

#[tokio::test]
async fn person_routing_excludes_disabled_unloaded_and_revoked_providers() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    let demo = install_pipeline_capability(ws.path());
    capability::install(&pool, &demo).await.unwrap();
    assert!(app::pipeline::list(&pool).await.unwrap().is_empty());
    activate(&pool, &pid, "demo").await;
    let dir = ws.path().join("extensions/second");
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    std::fs::copy(&demo.entry_path, dir.join("bin/demo")).unwrap();
    let text = std::fs::read_to_string(&demo.manifest_path).unwrap();
    std::fs::write(
        dir.join("capability.toml"),
        text.replacen("demo", "second", 1),
    )
    .unwrap();
    let second = capability::load(&dir).unwrap();
    capability::install(&pool, &second).await.unwrap();
    activate(&pool, &pid, "second").await;
    let choices = app::pipeline::available(&pool, Some(&pid)).await.unwrap();
    assert!(app::pipeline::select(choices.clone(), Some("demo-flow")).is_err());
    assert_eq!(
        app::pipeline::select(choices, Some("second:demo-flow"))
            .unwrap()
            .capability,
        "second"
    );
    assert!(
        capability::require_provider(&pool, Some(&pid), "script.propose")
            .await
            .is_err()
    );
    capability::set_person(&pool, &pid, "second", false)
        .await
        .unwrap();
    assert_eq!(
        capability::require_provider(&pool, Some(&pid), "script.propose")
            .await
            .unwrap()
            .0,
        "demo"
    );
    capability::set_person(&pool, &pid, "second", true)
        .await
        .unwrap();
    capability::set_enabled(&pool, "second", false)
        .await
        .unwrap();
    assert_eq!(
        app::pipeline::select(
            app::pipeline::available(&pool, Some(&pid)).await.unwrap(),
            None
        )
        .unwrap()
        .capability,
        "demo"
    );
    capability::set_enabled(&pool, "second", true)
        .await
        .unwrap();
    capability::revoke(&pool, "second", "input.read")
        .await
        .unwrap();
    assert_eq!(app::pipeline::list(&pool).await.unwrap().len(), 1);
    capability::uninstall(&pool, "second").await.unwrap();
    assert_eq!(app::pipeline::list(&pool).await.unwrap().len(), 1);
}

#[tokio::test]
async fn legacy_read_is_pure_and_resume_pins_original_manifest() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    let demo = install_pipeline_capability(ws.path());
    capability::install(&pool, &demo).await.unwrap();
    activate(&pool, &pid, "demo").await;
    let task_id = task::create(
        &pool,
        &pid,
        "draft",
        "fixture",
        &[StepSpec {
            kind: "draft".into(),
            name: Some("draft".into()),
            content: Some("fixture".into()),
        }],
    )
    .await
    .unwrap();
    insert_production(&pool, &pid, Some(&task_id)).await;
    sqlx::query("UPDATE productions SET pipeline=NULL,capability=NULL")
        .execute(&pool)
        .await
        .unwrap();
    let status = production::status(&pool, ws.path(), "Alice", "prod-1")
        .await
        .unwrap();
    assert_eq!(
        status["production"]["stages"][0]["operation"],
        "script.propose"
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM productions WHERE pipeline IS NULL")
            .fetch_one(&pool)
            .await
            .unwrap(),
        1
    );
    production::resume(&pool, ws.path(), "Alice", "prod-1", None, None)
        .await
        .unwrap();
    let original = std::fs::read_to_string(&demo.manifest_path).unwrap();
    capability::uninstall(&pool, "demo").await.unwrap();
    assert!(
        production::resume(&pool, ws.path(), "Alice", "prod-1", None, None)
            .await
            .is_err()
    );
    std::fs::write(&demo.manifest_path, original.replace("0.2.0", "0.3.0")).unwrap();
    let changed = capability::load(&demo.root).unwrap();
    capability::install(&pool, &changed).await.unwrap();
    activate(&pool, &pid, "demo").await;
    let err = production::resume(&pool, ws.path(), "Alice", "prod-1", None, None)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("清单已变更"), "{err}");
}

#[tokio::test]
async fn upgrade_preserves_bindings_and_blocks_contract_drift() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    let old = install_pipeline_capability(ws.path());
    capability::install(&pool, &old).await.unwrap();
    activate(&pool, &pid, "demo").await;
    insert_production(&pool, &pid, None).await;
    let hash = capability::manifest_sha256(&old).unwrap();
    sqlx::query("UPDATE productions SET provider_manifest_sha256=?")
        .bind(&hash)
        .execute(&pool)
        .await
        .unwrap();
    let next = ws.path().join("next");
    std::fs::create_dir_all(next.join("bin")).unwrap();
    std::fs::copy(&old.entry_path, next.join("bin/demo")).unwrap();
    let manifest = next.join("capability.toml");
    let body = std::fs::read_to_string(&old.manifest_path)
        .unwrap()
        .replace("0.2.0", "0.2.1");
    for bad in [
        body.replace("input.read", "network.send"),
        body.replace("draft", "changed"),
    ] {
        std::fs::write(&manifest, bad).unwrap();
        assert!(app::upgrade::run(&pool, &next, true).await.is_err());
    }
    std::fs::write(&manifest, body).unwrap();
    let plan = app::upgrade::run(&pool, &next, false).await.unwrap();
    assert_eq!(plan["productions"], 1);
    capability::ensure_authorized(&pool, &old).await.unwrap();
    let report = app::upgrade::run(&pool, &next, true).await.unwrap();
    assert_eq!(report["applied"], true);
    let next_cap = capability::load(&next).unwrap();
    capability::ensure_authorized(&pool, &next_cap)
        .await
        .unwrap();
    assert!(capability::is_loaded_for_person(&pool, &pid, "demo")
        .await
        .unwrap());
    let status = production::status(&pool, ws.path(), "Alice", "prod-1")
        .await
        .unwrap();
    assert_eq!(
        status["production"]["provider_manifest_sha256"],
        report["to_manifest"]
    );
    assert!(status["production"]["provider_error"].is_null());
    assert_eq!(
        app::upgrade::rollback(&pool, "demo", false).await.unwrap()["to"],
        "0.2.0"
    );
    app::upgrade::rollback(&pool, "demo", true).await.unwrap();
    capability::ensure_authorized(&pool, &old).await.unwrap();
    assert!(app::upgrade::rollback(&pool, "demo", true).await.is_err());
}
