//! M2 切片 10：任务状态机与断点恢复（E2E-05，testing.md §4.5）。

use std::path::Path;

use aip::app::task::StepSpec;
use aip::app::{self, task};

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

/// T02：工具产生副作用后、写回结果前中断（步骤卡 running）→ 恢复进 NeedsHuman
/// 保留核实线索；人工核实回填后继续，不重复副作用。
#[tokio::test]
async fn t02_crash_unknown_result_resolve_then_resume() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;

    let id = task::create(
        &pool,
        &pid,
        "中断任务",
        "工具执行后落稿交付",
        &[
            StepSpec {
                kind: "tool".into(),
                name: Some("抓取会话日志".into()),
                content: Some("提取交错顺序".into()),
            },
            StepSpec {
                kind: "draft".into(),
                name: Some("修复纪要".into()),
                content: Some("# 修复纪要\n\n已按交错顺序定位\n".into()),
            },
            StepSpec {
                kind: "deliver".into(),
                name: None,
                content: None,
            },
        ],
    )
    .await
    .unwrap();

    // 模拟：工具副作用已产生、结果未写回时进程中断（步骤卡 running）
    let steps: Vec<(String, i64)> =
        sqlx::query_as("SELECT step_id, ordinal FROM task_steps WHERE task_id=? ORDER BY ordinal")
            .bind(&id)
            .fetch_all(&pool)
            .await
            .unwrap();
    sqlx::query("UPDATE task_steps SET status='running' WHERE task_id=? AND step_id=?")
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

    // 恢复：结果未知 → NeedsHuman，核实线索保留在 stop_reason
    let state = task::run(&pool, ws.path(), &id).await.unwrap();
    assert_eq!(state, "NeedsHuman");
    let t = task::show(&pool, &id).await.unwrap();
    assert!(t.stop_reason.as_deref().unwrap().contains("结果未知"));
    assert_eq!(
        t.steps[0].status, "running",
        "核实前保持 running，不盲目重跑"
    );

    // 人工核实：副作用已落地，回填真实结果 → Paused
    let state = task::resolve_step(
        &pool,
        &id,
        &steps[0].0,
        true,
        Some(serde_json::json!({"tool_result": "sessions-123", "log_ref": "audit:abc"})),
    )
    .await
    .unwrap();
    assert_eq!(state, "Paused");

    // 继续：tool 已 done 跳过 → draft 落稿 → deliver 校验通过 → Completed
    let state = task::run(&pool, ws.path(), &id).await.unwrap();
    assert_eq!(state, "Completed");
    let docs = app::document::doc_list(&pool, &pid).await.unwrap();
    assert_eq!(docs.len(), 1, "工具步骤不产生重复副作用");

    // 防呆：confirm 缺 output_refs → 拒绝；终态任务不可再 resolve
    let err = task::resolve_step(&pool, &id, &steps[0].0, true, None)
        .await
        .unwrap_err();
    assert_eq!(err.code(), "E_USAGE");
    let err = task::resolve_step(&pool, &id, &steps[1].0, true, Some(serde_json::json!({})))
        .await
        .unwrap_err();
    assert_eq!(err.code(), "E_USAGE", "终态任务不可回填");
    pool.close().await;
}

/// T02b：reset 路径——人工核实副作用未落地允许重试；重试后工具门再次拦截。
#[tokio::test]
async fn t02b_resolve_reset_allows_retry() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;

    let id = task::create(
        &pool,
        &pid,
        "重试任务",
        "工具步骤",
        &[
            StepSpec {
                kind: "tool".into(),
                name: Some("执行检查".into()),
                content: None,
            },
            StepSpec {
                kind: "deliver".into(),
                name: None,
                content: None,
            },
        ],
    )
    .await
    .unwrap();

    // 工具门 → NeedsHuman（步骤 pending）
    let state = task::run(&pool, ws.path(), &id).await.unwrap();
    assert_eq!(state, "NeedsHuman");
    let t = task::show(&pool, &id).await.unwrap();
    let sid = t.steps[0].step_id.clone();

    // reset：人工核实未落地 → Paused，可重试
    let state = task::resolve_step(&pool, &id, &sid, false, None)
        .await
        .unwrap();
    assert_eq!(state, "Paused");

    // 重试：工具仍未实际执行 → 工具门再次拦截
    let state = task::run(&pool, ws.path(), &id).await.unwrap();
    assert_eq!(state, "NeedsHuman");

    // confirm 无证据不放行
    let err = task::resolve_step(&pool, &id, &sid, true, None)
        .await
        .unwrap_err();
    assert_eq!(err.code(), "E_USAGE");
    pool.close().await;
}

/// T01：依赖工具结果的任务，工具仅返回占位提示时，
/// 必需步骤不得记 done，交付被阻止，用户能看到缺失结果与恢复方式。
#[tokio::test]
async fn t01_tool_step_without_execution_blocks_delivery() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;

    let id = task::create(
        &pool,
        &pid,
        "工具任务",
        "先在对话中执行工具，再交付",
        &[
            StepSpec {
                kind: "tool".into(),
                name: Some("抓取会话日志".into()),
                content: Some("提取两个会话的交错顺序".into()),
            },
            StepSpec {
                kind: "deliver".into(),
                name: None,
                content: None,
            },
        ],
    )
    .await
    .unwrap();

    let state = task::run(&pool, ws.path(), &id).await.unwrap();
    assert_eq!(state, "NeedsHuman", "工具步骤未执行不得放行交付");

    let t = task::show(&pool, &id).await.unwrap();
    assert_eq!(t.steps[0].status, "pending", "占位跳过不得写 done");
    let reason = t.stop_reason.as_deref().unwrap_or("");
    assert!(reason.contains("工具"), "停止原因要指明缺什么：{reason}");
    assert!(
        reason.contains("resolve"),
        "停止原因要给出恢复方式（aip task resolve）：{reason}"
    );
    pool.close().await;
}

/// T03：draft 按给定内容确定性落稿；恢复已完成步骤不重复落稿、正文与输入一致。
#[tokio::test]
async fn t03_draft_fixed_content_resume_no_duplicate() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;

    let body1 = "# 第一章\n\n固定正文甲\n";
    let body2 = "# 第二章\n\n固定正文乙\n";
    let id = task::create(
        &pool,
        &pid,
        "落稿任务",
        "两章固定落稿",
        &[
            StepSpec {
                kind: "draft".into(),
                name: Some("章节一".into()),
                content: Some(body1.into()),
            },
            StepSpec {
                kind: "draft".into(),
                name: Some("章节二".into()),
                content: Some(body2.into()),
            },
            StepSpec {
                kind: "review".into(),
                name: None,
                content: None,
            },
        ],
    )
    .await
    .unwrap();

    // 首次运行：两章落稿，到 review 门
    let state = task::run(&pool, ws.path(), &id).await.unwrap();
    assert_eq!(state, "ReviewRequired");

    // 模拟中断后恢复：任务回到可运行态，已完成步骤不得重跑
    sqlx::query("UPDATE tasks SET state='Paused', stop_reason='模拟中断' WHERE task_id=?")
        .bind(&id)
        .execute(&pool)
        .await
        .unwrap();
    let state = task::run(&pool, ws.path(), &id).await.unwrap();
    assert_eq!(state, "ReviewRequired");

    let docs = app::document::doc_list(&pool, &pid).await.unwrap();
    assert_eq!(docs.len(), 2, "恢复不重复落稿");
    let mut texts: Vec<String> = docs
        .iter()
        .map(|d| {
            std::fs::read_to_string(ws.path().join("people").join(&pid).join(&d.rel_path)).unwrap()
        })
        .collect();
    let mut expected = vec![body1.to_string(), body2.to_string()];
    texts.sort();
    expected.sort();
    assert_eq!(texts, expected, "落稿正文与输入一致（不经模型改写）");
    pool.close().await;
}

/// T04：交付证据引用无效（文档不存在）时，accept 阻止验收并指出无效引用。
#[tokio::test]
async fn t04_accept_rejects_invalid_evidence_ref() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;

    let id = task::create(
        &pool,
        &pid,
        "验收任务",
        "草稿后审阅",
        &steps_draft_review(&["草稿甲"]),
    )
    .await
    .unwrap();
    let state = task::run(&pool, ws.path(), &id).await.unwrap();
    assert_eq!(state, "ReviewRequired");

    // 证据被撤销：done 步骤引用的文档不存在
    let steps: Vec<(String, i64)> =
        sqlx::query_as("SELECT step_id, ordinal FROM task_steps WHERE task_id=? ORDER BY ordinal")
            .bind(&id)
            .fetch_all(&pool)
            .await
            .unwrap();
    sqlx::query(
        "UPDATE task_steps SET output_refs='{\"document_id\":\"ghost-doc\"}' WHERE task_id=? AND step_id=?",
    )
    .bind(&id)
    .bind(&steps[0].0)
    .execute(&pool)
    .await
    .unwrap();

    let err = task::accept(&pool, &id).await.unwrap_err();
    assert_eq!(err.code(), "E_DOCUMENT_MISSING");
    assert!(
        err.to_string().contains("ghost-doc"),
        "错误要指出无效引用：{err}"
    );

    // 引用有效后可正常验收
    let (doc_id,): (String,) =
        sqlx::query_as("SELECT document_id FROM documents WHERE person_id=?")
            .bind(&pid)
            .fetch_one(&pool)
            .await
            .unwrap();
    sqlx::query("UPDATE task_steps SET output_refs=? WHERE task_id=? AND step_id=?")
        .bind(format!("{{\"document_id\":\"{doc_id}\"}}"))
        .bind(&id)
        .bind(&steps[0].0)
        .execute(&pool)
        .await
        .unwrap();
    task::accept(&pool, &id).await.unwrap();
    let t = task::show(&pool, &id).await.unwrap();
    assert_eq!(t.state, "Completed");
    pool.close().await;
}

/// T04b：deliver 门证据校验——引用无效时交付被阻止进 NeedsHuman；
/// 经 resolve --confirm 修正引用后可继续交付。
#[tokio::test]
async fn t04b_deliver_gate_blocks_invalid_evidence_then_repairs() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;

    let id = task::create(
        &pool,
        &pid,
        "交付任务",
        "落稿后交付",
        &[
            StepSpec {
                kind: "draft".into(),
                name: Some("章节一".into()),
                content: Some("# 章节\n\n正文\n".into()),
            },
            StepSpec {
                kind: "deliver".into(),
                name: None,
                content: None,
            },
        ],
    )
    .await
    .unwrap();

    // 模拟证据被撤销：done 步骤引用的文档不存在（步骤跳过运行，直接进交付门）
    let steps: Vec<(String, i64)> =
        sqlx::query_as("SELECT step_id, ordinal FROM task_steps WHERE task_id=? ORDER BY ordinal")
            .bind(&id)
            .fetch_all(&pool)
            .await
            .unwrap();
    sqlx::query(
        "UPDATE task_steps SET status='done', output_refs='{\"document_id\":\"ghost-doc\"}' WHERE task_id=? AND step_id=?",
    )
    .bind(&id)
    .bind(&steps[0].0)
    .execute(&pool)
    .await
    .unwrap();

    // 交付被阻止 → NeedsHuman，指明无效引用
    let state = task::run(&pool, ws.path(), &id).await.unwrap();
    assert_eq!(state, "NeedsHuman");
    let t = task::show(&pool, &id).await.unwrap();
    let reason = t.stop_reason.as_deref().unwrap();
    assert!(
        reason.contains("ghost-doc"),
        "停止原因指出无效引用：{reason}"
    );
    assert_eq!(t.steps[1].status, "pending", "deliver 步骤不得放行");

    // 人工修正：真实草稿存在后经 resolve --confirm 回填有效引用 → Paused
    let o = app::document::draft_create(&pool, ws.path(), &pid, "章节一", "# 章节\n\n正文\n")
        .await
        .unwrap();
    let state = task::resolve_step(
        &pool,
        &id,
        &steps[0].0,
        true,
        Some(serde_json::json!({"document_id": o.document_id})),
    )
    .await
    .unwrap();
    assert_eq!(state, "Paused");

    // 继续：交付门校验通过 → Completed
    let state = task::run(&pool, ws.path(), &id).await.unwrap();
    assert_eq!(state, "Completed");
    pool.close().await;
}

#[tokio::test]
async fn concurrent_dispatch_has_one_owner() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    let id = task::create(&pool, &pid, "work", "draft", &steps_draft_review(&["one"]))
        .await
        .unwrap();
    let (x, y) = tokio::join!(
        task::run(&pool, ws.path(), &id),
        task::run(&pool, ws.path(), &id)
    );
    assert!(matches!(
        (&x, &y),
        (Ok(_), Err(aip::error::AipError::Busy(_))) | (Err(aip::error::AipError::Busy(_)), Ok(_))
    ));
    assert_eq!(
        task::show(&pool, &id).await.unwrap().state,
        "ReviewRequired"
    );
    assert_eq!(app::document::doc_list(&pool, &pid).await.unwrap().len(), 1);
}
