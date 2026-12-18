//! M3 收口：掌握门（D10）——练习→评测→人工确认 mastered→回归失败自动降级。

use std::path::Path;

use vpeople::app::{self, document, learning};

async fn setup(ws: &Path) -> sqlx::SqlitePool {
    app::workspace::init(ws, false).await.unwrap();
    let pool = app::open_workspace(ws).await.unwrap();
    app::person::create(&pool, &ws.join("people"), "Alice", "")
        .await
        .unwrap();
    pool
}

async fn make_suite(
    ws: &Path,
    _pool: &sqlx::SqlitePool,
    pid: &str,
    suite_id: &str,
    sections: &[&str],
) -> String {
    let suite_dir = ws
        .join("people")
        .join(pid)
        .join("evaluations")
        .join(suite_id);
    std::fs::create_dir_all(&suite_dir).unwrap();
    let sections_json: Vec<String> = sections.iter().map(|s| format!("\"{s}\"")).collect();
    let body = format!(
        r##"{{"schema_version":1,"suite_id":"{suite_id}","task_template":"t",
             "cases":[{{"case_id":"c1","frozen":true,
             "expected":{{"must_contain_sections":[{}],"require_citations":true}}}}]}}"##,
        sections_json.join(",")
    );
    std::fs::write(suite_dir.join("suite.json"), body).unwrap();
    vpeople::app::learning::load_suite(ws, pid, suite_id)
        .unwrap()
        .1
}

async fn artifact(pool: &sqlx::SqlitePool, ws: &Path, pid: &str, good: bool) -> String {
    let content = if good {
        "# 纪要\n\n## 决策\n\n- A\n\n## 行动项\n\n- B\n\n（来源：doc.md@rev1）\n"
    } else {
        "退化后的内容\n"
    };
    let d = document::draft_create(pool, ws, pid, if good { "good" } else { "bad" }, content)
        .await
        .unwrap();
    d.document_id
}

#[tokio::test]
async fn full_mastery_lifecycle_with_gate_and_demotion() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    let (activity, skill) = learning::start(&pool, &pid, "学会纪要", Some("纪要起草"))
        .await
        .unwrap();
    let skill = skill.unwrap();
    let suite_hash = make_suite(ws.path(), &pool, &pid, "suite-skill", &["决策", "行动项"]).await;
    let _ = suite_hash;
    let _ = activity;

    // learning 态不能直接 master（D10 须先练习）
    let err = learning::master(&pool, &pid, &skill, "any")
        .await
        .unwrap_err();
    assert_eq!(err.code(), "E_USAGE");

    // 练习 → practicing
    let state = learning::practice(&pool, &pid, &skill).await.unwrap();
    assert_eq!(state, "practicing");

    // 评测通过 → 但未人工确认前状态不变
    let good = artifact(&pool, ws.path(), &pid, true).await;
    let report = learning::evaluate(
        &pool,
        ws.path(),
        &pid,
        &skill,
        Some("suite-skill"),
        &good,
        "scripted",
    )
    .await
    .unwrap();
    assert_eq!(report.verdict, "pass");
    let (state,): (String,) = sqlx::query_as("SELECT state FROM skills WHERE skill_id=?")
        .bind(&skill)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(state, "practicing", "未人工确认不得 mastered");

    // 人工确认（引用 pass 评测）→ mastered
    learning::master(&pool, &pid, &skill, &report.eval_run_id)
        .await
        .unwrap();
    let (state, mastery): (String, Option<String>) =
        sqlx::query_as("SELECT state, mastery_revision FROM skills WHERE skill_id=?")
            .bind(&skill)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(state, "mastered");
    assert_eq!(mastery.as_deref(), Some(report.eval_run_id.as_str()));

    // 用失败评测尝试 master → 策略拒绝
    let bad = artifact(&pool, ws.path(), &pid, false).await;
    let bad_report = learning::evaluate(
        &pool,
        ws.path(),
        &pid,
        &skill,
        Some("suite-skill"),
        &bad,
        "scripted",
    )
    .await
    .unwrap();
    assert_eq!(bad_report.verdict, "failed");
    let err = learning::master(&pool, &pid, &skill, &bad_report.eval_run_id)
        .await
        .unwrap_err();
    assert_eq!(err.code(), "E_POLICY_DENIED");

    // 回归检查：mastered + 失败 → 自动降级 practicing + 审计 skill.regressed
    let (state2, _) = learning::regression_check(
        &pool,
        ws.path(),
        &pid,
        &skill,
        "suite-skill",
        &bad,
        "scripted",
    )
    .await
    .unwrap();
    assert_eq!(state2, "practicing");
    let events: Vec<(String,)> =
        sqlx::query_as("SELECT event_type FROM audit_events WHERE event_type='skill.regressed'")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(events.len(), 1);

    // 重新走通：练习→评测通过→master
    learning::practice(&pool, &pid, &skill).await.unwrap();
    let good2 = artifact(&pool, ws.path(), &pid, true).await;
    let r2 = learning::evaluate(
        &pool,
        ws.path(),
        &pid,
        &skill,
        Some("suite-skill"),
        &good2,
        "scripted",
    )
    .await
    .unwrap();
    learning::master(&pool, &pid, &skill, &r2.eval_run_id)
        .await
        .unwrap();
    let (state3,): (String,) = sqlx::query_as("SELECT state FROM skills WHERE skill_id=?")
        .bind(&skill)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(state3, "mastered");
    pool.close().await;
}
