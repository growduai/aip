//! 制作失败后看得见真实原因（testing.md §4.5 断点恢复）。
//!
//! **为什么**：任务失败后 `task::run` 只让 `Planned`/`Paused`/`Running` 再跑，
//! `production resume` 于是先报「任务状态 Failed 不可运行」——
//! 真实原因（缺字体、缺能力、缺素材）藏在那句话后面，修因的人看不到该修什么。

use std::path::Path;

use aip::app::task::StepSpec;
use aip::app::{self, production, task};

async fn setup(ws_dir: &Path) -> sqlx::SqlitePool {
    app::workspace::init(ws_dir, false).await.unwrap();
    let pool = app::open_workspace(ws_dir).await.unwrap();
    app::person::create(&pool, &ws_dir.join("people"), "Alice", "")
        .await
        .unwrap();
    pool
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

async fn insert_production(pool: &sqlx::SqlitePool, pid: &str, task_id: &str) {
    let now = aip::ids::now_iso();
    sqlx::query(
        "INSERT INTO productions(production_id,person_id,title,source_name,source_sha256,\
         script_task_id,stage,status,created_at,updated_at) VALUES(?,?,?,?,?,?,?,?,?,?)",
    )
    .bind("prod-1")
    .bind(pid)
    .bind("制作一")
    .bind("来源.md")
    .bind("0".repeat(64))
    .bind(task_id)
    .bind("script")
    .bind("active")
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await
    .unwrap();
}

#[tokio::test]
async fn resume_reports_why_the_task_failed() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    let task_id = failing_task(&pool, ws.path(), &pid).await;
    insert_production(&pool, &pid, &task_id).await;

    let value = production::resume(&pool, ws.path(), "Alice", "prod-1", 0)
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
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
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
    insert_production(&pool, &pid, &task_id).await;

    let value = production::resume(&pool, ws.path(), "Alice", "prod-1", 0)
        .await
        .unwrap();
    assert!(
        value.get("blocked").is_none(),
        "可运行的任务不该被当成受阻：{value}"
    );
}
