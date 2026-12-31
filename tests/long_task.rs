//! 迭代第 4 轮「长期任务」（vai docs/iteration.md §二）：
//! 步数预算暂停与恢复、每步输入版本与验证结果、跨会话恢复到最近已确认步骤、
//! 恢复后不重复落稿或交付。

use aip::app::task::StepSpec;
use aip::app::{self, task};

async fn setup(dir: &std::path::Path) -> sqlx::SqlitePool {
    app::workspace::init(dir, false).await.unwrap();
    let pool = app::open_workspace(dir).await.unwrap();
    app::person::create(&pool, &dir.join("people"), "墨白", "")
        .await
        .unwrap();
    pool
}

fn draft_steps(names: &[&str]) -> Vec<StepSpec> {
    let mut v: Vec<StepSpec> = names
        .iter()
        .map(|n| StepSpec {
            kind: "draft".into(),
            name: Some((*n).to_string()),
            content: Some(format!("# {n}\n\n正文\n")),
        })
        .collect();
    v.push(StepSpec {
        kind: "deliver".into(),
        name: None,
        content: None,
    });
    v
}

/// 步数预算：达到上限转 Paused；resume 预算重新计，续跑到交付，无重复落稿。
#[tokio::test]
async fn r4_budget_pauses_then_resumes_without_duplicate_drafts() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;

    let id = task::create_with_budget(
        &pool,
        &pid,
        "长任务",
        "三章落稿后交付",
        &draft_steps(&["章一", "章二", "章三"]),
        serde_json::json!({"max_steps": 2}),
    )
    .await
    .unwrap();

    // 第一轮：预算 2 → 两章落稿后暂停
    let state = task::run(&pool, dir.path(), &id).await.unwrap();
    assert_eq!(state, "Paused", "预算耗尽应暂停而非完成");
    let t = task::show(&pool, &id).await.unwrap();
    assert!(
        t.stop_reason.as_deref().unwrap().contains("预算"),
        "停止原因说明预算：{:?}",
        t.stop_reason
    );
    assert_eq!(t.steps.iter().filter(|s| s.status == "done").count(), 2);
    let docs = app::document::doc_list(&pool, &pid).await.unwrap();
    assert_eq!(docs.len(), 2, "只落了两章");

    // 第二轮（恢复）：预算重新计 → 章三落稿 + 交付门 → Completed
    let state = task::run(&pool, dir.path(), &id).await.unwrap();
    assert_eq!(state, "Completed");
    let docs = app::document::doc_list(&pool, &pid).await.unwrap();
    assert_eq!(docs.len(), 3, "恢复后不重复落稿");

    // 终态不可再跑
    let err = task::run(&pool, dir.path(), &id).await.unwrap_err();
    assert_eq!(err.code(), "E_USAGE");
}

/// 每步记录输入版本与验证结果：draft 记 Person head + 内容哈希 + document_exists；
/// resolve 回填报 output_refs_present。task show 可见。
#[tokio::test]
async fn r4_steps_record_input_version_and_verification() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;

    // 先提交一次，让 head 存在（输入版本可指向确定的 Person revision）
    aip::core::timeline::commit(&pool, dir.path(), &pid, "main", "基线提交", "user")
        .await
        .unwrap();

    let id = task::create(
        &pool,
        &pid,
        "记录任务",
        "落稿 + 工具回填",
        &[
            StepSpec {
                kind: "draft".into(),
                name: Some("纪要".into()),
                content: Some("# 纪要\n\n正文\n".into()),
            },
            StepSpec {
                kind: "tool".into(),
                name: Some("核验".into()),
                content: None,
            },
        ],
    )
    .await
    .unwrap();
    let state = task::run(&pool, dir.path(), &id).await.unwrap();
    assert_eq!(state, "NeedsHuman");

    // draft 步骤：输入版本含 person_commit 与 content_hash，验证结果 ok
    let rows: Vec<(String, String, Option<String>)> = sqlx::query_as(
        "SELECT kind, input_version, verify_result FROM task_steps \
         WHERE task_id=? AND kind='draft'",
    )
    .bind(&id)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(rows.len(), 1);
    let iv: serde_json::Value = serde_json::from_str(&rows[0].1).unwrap();
    assert!(
        iv.get("person_commit").and_then(|v| v.as_str()).is_some(),
        "输入版本记录 Person head：{iv}"
    );
    assert!(
        iv.get("content_hash").and_then(|v| v.as_str()).is_some(),
        "输入版本记录产物哈希：{iv}"
    );
    let vr: serde_json::Value =
        serde_json::from_str::<serde_json::Value>(rows[0].2.as_deref().unwrap_or("null")).unwrap();
    assert_eq!(vr["checks"][0]["check"], "document_exists");
    assert_eq!(vr["checks"][0]["ok"], true);

    // tool 步骤人工回填：记录 output_refs_present + resolved_by
    let t = task::show(&pool, &id).await.unwrap();
    let sid = t
        .steps
        .iter()
        .find(|s| s.kind == "tool")
        .unwrap()
        .step_id
        .clone();
    task::resolve_step(
        &pool,
        &id,
        &sid,
        true,
        Some(serde_json::json!({"tool_result": "done"})),
    )
    .await
    .unwrap();
    let (iv2, vr2): (String, String) = sqlx::query_as(
        "SELECT input_version, verify_result FROM task_steps \
         WHERE task_id=? AND kind='tool'",
    )
    .bind(&id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(iv2.contains("resolved_by"), "回填记录裁决者：{iv2}");
    assert!(vr2.contains("output_refs_present"), "回填报验证结果：{vr2}");

    // task show 展示两字段
    let t = task::show(&pool, &id).await.unwrap();
    let draft_step = t.steps.iter().find(|s| s.kind == "draft").unwrap();
    assert!(draft_step.verify_result.is_some(), "show 携带验证结果");
    assert!(
        draft_step.input_version.get("person_commit").is_some(),
        "show 携带输入版本"
    );
}

/// 跨会话恢复：预算暂停后模拟进程重启（关旧连接、开新连接），
/// 恢复到最近已确认步骤续跑，不重复落稿或交付。
#[tokio::test]
async fn r4_cross_session_resume_from_last_confirmed_step() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    let id = task::create_with_budget(
        &pool,
        &pid,
        "跨会话任务",
        "两章落稿后交付",
        &draft_steps(&["甲", "乙"]),
        serde_json::json!({"max_steps": 1}),
    )
    .await
    .unwrap();

    // 会话一：一章后预算暂停
    let state = task::run(&pool, dir.path(), &id).await.unwrap();
    assert_eq!(state, "Paused");
    let docs_after_first = app::document::doc_list(&pool, &pid).await.unwrap();
    assert_eq!(docs_after_first.len(), 1);
    pool.close().await;

    // 会话二（新连接 = 模拟进程重启）：恢复续跑到交付
    let pool2 = app::open_workspace(dir.path()).await.unwrap();
    let state = task::run(&pool2, dir.path(), &id).await.unwrap();
    assert_eq!(state, "Completed");
    let docs = app::document::doc_list(&pool2, &pid).await.unwrap();
    assert_eq!(docs.len(), 2, "不重复落稿");
    let t = task::show(&pool2, &id).await.unwrap();
    assert_eq!(t.state, "Completed");
    pool2.close().await;
}

/// 无预算（缺省 {}）向后兼容：一次跑完不受影响。
#[tokio::test]
async fn r4_no_budget_backward_compatible() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    let id = task::create(
        &pool,
        &pid,
        "兼容任务",
        "无预算一次跑完",
        &draft_steps(&["一", "二"]),
    )
    .await
    .unwrap();
    let state = task::run(&pool, dir.path(), &id).await.unwrap();
    assert_eq!(state, "Completed");
    let docs = app::document::doc_list(&pool, &pid).await.unwrap();
    assert_eq!(docs.len(), 2);
    pool.close().await;
}

#[tokio::test]
async fn running_worker_respects_user_stop_before_delivery() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    for status in ["Paused", "Cancelled"] {
        let names: Vec<_> = (0..12).map(|n| format!("{status}-{n}")).collect();
        let steps = draft_steps(&names.iter().map(String::as_str).collect::<Vec<_>>());
        let id = task::create(&pool, &pid, "并发", "暂停", &steps)
            .await
            .unwrap();
        let stop = async {
            loop {
                let state: String = sqlx::query_scalar("SELECT state FROM tasks WHERE task_id=?")
                    .bind(&id)
                    .fetch_one(&pool)
                    .await
                    .unwrap();
                if state == "Running" {
                    break;
                }
                assert_eq!(state, "Planned");
                tokio::task::yield_now().await;
            }
            if status == "Paused" {
                task::pause(&pool, &id).await.unwrap()
            } else {
                task::cancel(&pool, &id).await.unwrap()
            }
        };
        let (result, ()) = tokio::join!(task::run(&pool, dir.path(), &id), stop);
        assert_eq!(result.unwrap(), status);
        let info = task::show(&pool, &id).await.unwrap();
        assert_eq!(info.state, status);
        assert_eq!(info.steps.last().unwrap().status, "pending");
        if status == "Paused" {
            assert_eq!(
                task::run(&pool, dir.path(), &id).await.unwrap(),
                "Completed"
            );
        }
    }
}
