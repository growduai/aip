//! M2 切片 10：任务状态机与断点恢复（E2E-05，testing.md §4.5）。

use std::path::Path;

use vpeople::app::task::StepSpec;
use vpeople::app::{self, task};

async fn setup(ws_dir: &Path) -> sqlx::SqlitePool {
    app::workspace::init(ws_dir, false).await.unwrap();
    let pool = app::open_workspace(ws_dir).await.unwrap();
    app::person::create(&pool, &ws_dir.join("people"), "Alice", "")
        .await
        .unwrap();
    pool
}

fn steps_draft_review(steps: &[&str]) -> Vec<StepSpec> {
    let mut v: Vec<StepSpec> = steps
        .iter()
        .map(|n| StepSpec {
            kind: "draft".into(),
            name: Some((*n).to_string()),
            content: Some(format!("# {n}\n\n内容\n")),
        })
        .collect();
    v.push(StepSpec {
        kind: "review".into(),
        name: None,
        content: None,
    });
    v
}

#[tokio::test]
async fn run_to_review_then_accept_completes() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;

    let id = task::create(
        &pool,
        &pid,
        "纪要任务",
        "起草并交付",
        &steps_draft_review(&["草稿甲", "草稿乙"]),
    )
    .await
    .unwrap();
    let state = task::run(&pool, ws.path(), &id).await.unwrap();
    assert_eq!(state, "ReviewRequired");

    // 两个草稿都存在
    let docs = app::document::doc_list(&pool, &pid).await.unwrap();
    assert_eq!(docs.len(), 2);

    task::accept(&pool, &id).await.unwrap();
    let t = task::show(&pool, &id).await.unwrap();
    assert_eq!(t.state, "Completed");
    // done 步骤不被重复执行
    let state2 = task::run(&pool, ws.path(), &id).await;
    assert!(state2.is_err(), "终态不可再运行");
    pool.close().await;
}

#[tokio::test]
async fn e2e05_crash_mid_step_resumes_without_replaying_side_effects() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;

    let id = task::create(
        &pool,
        &pid,
        "多步任务",
        "三步草稿",
        &steps_draft_review(&["步骤一", "步骤二", "步骤三"]),
    )
    .await
    .unwrap();

    // 模拟崩溃：步骤一已完成，步骤二卡在 running（副作用结果未知）
    let steps: Vec<(String, i64)> =
        sqlx::query_as("SELECT step_id, ordinal FROM task_steps WHERE task_id=? ORDER BY ordinal")
            .bind(&id)
            .fetch_all(&pool)
            .await
            .unwrap();
    sqlx::query("UPDATE task_steps SET status='done', output_refs='{\"document_id\":\"d1\"}' WHERE task_id=? AND step_id=?")
        .bind(&id).bind(&steps[0].0).execute(&pool).await.unwrap();
    sqlx::query("UPDATE task_steps SET status='running' WHERE task_id=? AND step_id=?")
        .bind(&id)
        .bind(&steps[1].0)
        .execute(&pool)
        .await
        .unwrap();

    // 恢复：running 步骤不盲目重跑 → NeedsHuman
    let state = task::run(&pool, ws.path(), &id).await.unwrap();
    assert_eq!(state, "NeedsHuman");
    let t = task::show(&pool, &id).await.unwrap();
    assert!(t.stop_reason.as_deref().unwrap().contains("结果未知"));

    // 步骤二的草稿未被创建（副作用没有重放）
    let docs = app::document::doc_list(&pool, &pid).await.unwrap();
    assert!(docs.is_empty(), "running 中断的步骤不得自动重跑");

    // NeedsHuman 状态下 resume 被策略拒绝（要求人工核实后 accept/cancel）
    let err = task::run(&pool, ws.path(), &id).await.unwrap_err();
    assert_eq!(err.code(), "E_USAGE");
    pool.close().await;
}

#[tokio::test]
async fn paused_task_resumes_from_pending_step() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    let id = task::create(
        &pool,
        &pid,
        "暂停任务",
        "两步",
        &steps_draft_review(&["甲", "乙"]),
    )
    .await
    .unwrap();

    // 完成第一步后暂停（模拟运行中暂停：状态先置 Running）
    let steps: Vec<(String, i64)> =
        sqlx::query_as("SELECT step_id, ordinal FROM task_steps WHERE task_id=? ORDER BY ordinal")
            .bind(&id)
            .fetch_all(&pool)
            .await
            .unwrap();
    sqlx::query(
        "UPDATE task_steps SET status='done', output_refs='{}' WHERE task_id=? AND step_id=?",
    )
    .bind(&id)
    .bind(&steps[0].0)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("UPDATE tasks SET state='Running' WHERE task_id=?")
        .bind(&id)
        .execute(&pool)
        .await
        .unwrap();
    task::pause(&pool, &id).await.unwrap();
    let t = task::show(&pool, &id).await.unwrap();
    assert_eq!(t.state, "Paused");

    // 恢复：只执行剩余步骤，直达 review 门
    let state = task::run(&pool, ws.path(), &id).await.unwrap();
    assert_eq!(state, "ReviewRequired");
    let docs = app::document::doc_list(&pool, &pid).await.unwrap();
    assert_eq!(docs.len(), 1, "只有第二步被执行");
    pool.close().await;
}

#[tokio::test]
async fn cancel_and_states() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    let id = task::create(&pool, &pid, "取消", "x", &steps_draft_review(&["a"]))
        .await
        .unwrap();
    task::cancel(&pool, &id).await.unwrap();
    let err = task::cancel(&pool, &id).await.unwrap_err();
    assert_eq!(err.code(), "E_USAGE");
    let err = task::run(&pool, ws.path(), &id).await.unwrap_err();
    assert_eq!(err.code(), "E_USAGE");
    pool.close().await;
}
