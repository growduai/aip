//! 迭代第 5 轮「成长验证」（vai docs/iteration.md §二/§五）：
//! 规则四分类、一次性要求交付消费、评测三项分记、分支对照与接受/拒绝/回滚/复验。

use aip::app::task::StepSpec;
use aip::app::{self, learning, task};
use aip::services::memory;

async fn setup(dir: &std::path::Path) -> sqlx::SqlitePool {
    app::workspace::init(dir, false).await.unwrap();
    let pool = app::open_workspace(dir).await.unwrap();
    app::person::create(&pool, &dir.join("people"), "大猫", "")
        .await
        .unwrap();
    pool
}

async fn add_active_scoped(
    pool: &sqlx::SqlitePool,
    pid: &str,
    content: &str,
    category: &str,
    scope: serde_json::Value,
) -> String {
    let c = memory::propose(
        pool,
        pid,
        content,
        category,
        serde_json::json!([{"kind": "user_feedback"}]),
    )
    .await
    .unwrap();
    let mid = memory::accept(pool, pid, &c.candidate_id, None)
        .await
        .unwrap();
    if !scope.is_null() {
        memory::set_scope(pool, pid, &mid, scope).await.unwrap();
    }
    mid
}

fn write_suite(dir: &std::path::Path, pid: &str, suite_id: &str) {
    let p = dir
        .join("people")
        .join(pid)
        .join("evaluations")
        .join(suite_id);
    std::fs::create_dir_all(&p).unwrap();
    std::fs::write(
        p.join("suite.json"),
        r#"{"suite_id":"suite-growth","task_template":"并发结论","cases":[
            {"case_id":"c1","frozen":true,
             "expected":{"must_contain_sections":["可复现顺序"],"require_citations":true}}]}"#,
    )
    .unwrap();
}

async fn draft_doc(
    pool: &sqlx::SqlitePool,
    dir: &std::path::Path,
    pid: &str,
    name: &str,
    with_section: bool,
) -> String {
    let section = if with_section {
        "## 可复现顺序\n\n会话 A 先加锁，会话 B 后加锁。\n\n"
    } else {
        ""
    };
    let body = format!("# 结论\n\n{section}（来源：doc1@rev1）\n");
    let o = app::document::draft_create(pool, dir, pid, name, &body)
        .await
        .unwrap();
    o.document_id
}

// ===== 四分类 =====

#[tokio::test]
async fn r5_four_kinds_classified_and_pending_inert() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;

    let one_off = add_active_scoped(
        &pool,
        &pid,
        "本章删掉心理独白。",
        "rule",
        serde_json::json!({"one_off": true}),
    )
    .await;
    let pref = add_active_scoped(
        &pool,
        &pid,
        "本作品用动作表现紧张。",
        "rule",
        serde_json::json!({"project": "老邮局"}),
    )
    .await;
    let fact = add_active_scoped(
        &pool,
        &pid,
        "密信交接地点是渡口邮局。",
        "fact",
        serde_json::json!({}),
    )
    .await;
    let general = add_active_scoped(
        &pool,
        &pid,
        "结论先行，证据随后。",
        "rule",
        serde_json::json!({}),
    )
    .await;

    let all = memory::select_for_context(&pool, &pid, None, "", 10)
        .await
        .unwrap();
    let kind_of = |id: &str| -> &'static str {
        let cm = all.iter().find(|cm| cm.memory.memory_id == id).unwrap();
        memory::classify(&cm.memory)
    };
    let kinds = [
        kind_of(&one_off),
        kind_of(&pref),
        kind_of(&fact),
        kind_of(&general),
    ];
    assert_eq!(
        kinds,
        ["one_off", "project_pref", "fact_fix", "general"],
        "四分类各归其类：{kinds:?}"
    );

    // 未审核候选（任何分类）不进上下文（INV-04）
    memory::propose(
        &pool,
        &pid,
        "pending 的一次性要求不该出现。",
        "rule",
        serde_json::json!([{"kind": "user_feedback"}]),
    )
    .await
    .unwrap();
    let picked = memory::select_for_context(&pool, &pid, None, "", 10)
        .await
        .unwrap();
    assert!(
        picked
            .iter()
            .all(|cm| !cm.memory.content.contains("pending")),
        "未审核候选不进入上下文"
    );
    pool.close().await;
}

// ===== 一次性要求交付消费 =====

#[tokio::test]
async fn r5_one_off_consumed_on_delivery_not_before() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;

    let one_off = add_active_scoped(
        &pool,
        &pid,
        "本章删掉心理独白。",
        "rule",
        serde_json::json!({"one_off": true}),
    )
    .await;
    let pref = add_active_scoped(
        &pool,
        &pid,
        "本作品用动作表现紧张。",
        "rule",
        serde_json::json!({"project": "老邮局"}),
    )
    .await;

    // 任务未完成（tool 门 NeedsHuman）→ 不消费
    let id = task::create(
        &pool,
        &pid,
        "未完成任务",
        "工具后交付",
        &[
            StepSpec {
                kind: "tool".into(),
                name: Some("核验".into()),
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
    assert_eq!(
        task::run(&pool, dir.path(), &id).await.unwrap(),
        "NeedsHuman"
    );
    let active: Vec<(String,)> =
        sqlx::query_as("SELECT memory_id FROM memories WHERE person_id=? AND status='active'")
            .bind(&pid)
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(active.len(), 2, "任务未完成不消费一次性要求");

    // 交付 → 一次性过期，项目偏好留存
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
        Some(serde_json::json!({"ok": true})),
    )
    .await
    .unwrap();
    assert_eq!(
        task::run(&pool, dir.path(), &id).await.unwrap(),
        "Completed"
    );
    let statuses: Vec<(String, String)> =
        sqlx::query_as("SELECT memory_id, status FROM memories WHERE person_id=?")
            .bind(&pid)
            .fetch_all(&pool)
            .await
            .unwrap();
    let st = |id: &String| {
        statuses
            .iter()
            .find(|(i, _)| i == id)
            .map(|(_, s)| s.as_str())
    };
    assert_eq!(st(&one_off), Some("expired"), "一次性要求交付即消费");
    assert_eq!(st(&pref), Some("active"), "项目偏好不受交付影响");

    // accept 路径同样消费
    let one_off2 = add_active_scoped(
        &pool,
        &pid,
        "下一章只用对话推进。",
        "rule",
        serde_json::json!({"one_off": true}),
    )
    .await;
    let id2 = task::create(
        &pool,
        &pid,
        "审阅任务",
        "草稿后审阅",
        &[
            StepSpec {
                kind: "draft".into(),
                name: Some("章".into()),
                content: Some("# 章\n\n正文\n".into()),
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
    assert_eq!(
        task::run(&pool, dir.path(), &id2).await.unwrap(),
        "ReviewRequired"
    );
    task::accept(&pool, &id2).await.unwrap();
    let (s2,): (String,) =
        sqlx::query_as("SELECT status FROM memories WHERE person_id=? AND memory_id=?")
            .bind(&pid)
            .bind(&one_off2)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(s2, "expired", "accept 路径消费一次性要求");
    pool.close().await;
}

// ===== 评测三项分记 =====

#[tokio::test]
async fn r5_eval_metrics_split_three_checks_with_branch() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    write_suite(dir.path(), &pid, "suite-growth");
    let doc = draft_doc(&pool, dir.path(), &pid, "产物甲", false).await;

    let report = learning::run_suite(&pool, dir.path(), &pid, "suite-growth", &doc, "mock")
        .await
        .unwrap();
    let (metrics,): (String,) =
        sqlx::query_as("SELECT metrics_json FROM evaluation_runs WHERE eval_run_id=?")
            .bind(&report.eval_run_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    let m: serde_json::Value = serde_json::from_str(&metrics).unwrap();
    let checks = &m["checks"];
    assert_eq!(checks["marker_present"], true, "第一项：标记存在");
    assert_eq!(checks["citations_parsed"], 1, "第二项：引用可解析形态");
    assert_eq!(checks["citations_total"], 1);
    assert_eq!(
        checks["evidence_support"], "pending",
        "第三项显式 pending 不冒充"
    );
    assert_eq!(m["branch"], "main", "评估绑定分支");
    assert!(m["person_commit"].is_null() || m["person_commit"].is_string());
    pool.close().await;
}

// ===== 分支对照：接受 / 拒绝 / 回滚 / 复验 =====

#[tokio::test]
async fn r5_branch_compare_accept_reject_rollback_reverify() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    write_suite(dir.path(), &pid, "suite-growth");

    // 基线（main）：产物缺「可复现顺序」→ 失败
    let base_doc = draft_doc(&pool, dir.path(), &pid, "基线产物", false).await;
    let base = learning::run_suite(&pool, dir.path(), &pid, "suite-growth", &base_doc, "mock")
        .await
        .unwrap();
    assert_eq!(base.verdict, "failed");

    // 分叉候选分支；接受规则（人工裁决）；候选产物补上章节 → 通过
    aip::core::timeline::commit(&pool, dir.path(), &pid, "main", "基线", "user")
        .await
        .unwrap();
    aip::core::timeline::branch_create(&pool, &pid, "candidate", None)
        .await
        .unwrap();
    aip::core::timeline::checkout(&pool, &pid, "candidate")
        .await
        .unwrap();
    let c = memory::propose(
        &pool,
        &pid,
        "写并发结论时，先给可复现的会话交错顺序。",
        "rule",
        serde_json::json!([{"kind": "user_feedback"}]),
    )
    .await
    .unwrap();
    let (mid, _) = learning::accept_rule_candidate(
        &pool,
        dir.path(),
        &pid,
        &c.candidate_id,
        None,
        None,
        None,
        "mock",
    )
    .await
    .unwrap();
    assert!(mid.is_some(), "接受生效");

    let cand_doc = draft_doc(&pool, dir.path(), &pid, "候选产物", true).await;
    let cand = learning::run_suite(&pool, dir.path(), &pid, "suite-growth", &cand_doc, "mock")
        .await
        .unwrap();
    assert_eq!(cand.verdict, "pass");

    // 对照：候选优于基线；评估行各自绑定当时分支
    let report = learning::growth_compare(
        &pool,
        dir.path(),
        &pid,
        "suite-growth",
        &base_doc,
        &cand_doc,
        "mock",
    )
    .await
    .unwrap();
    assert_eq!(report.delta_passed, 1);
    assert_eq!(report.verdict, "improved");
    let branches: Vec<(String,)> = sqlx::query_as(
        "SELECT metrics_json FROM evaluation_runs WHERE person_id=? AND suite_id='suite-growth'",
    )
    .bind(&pid)
    .fetch_all(&pool)
    .await
    .unwrap();
    let has_candidate_branch = branches
        .iter()
        .any(|(m,)| serde_json::from_str::<serde_json::Value>(m).unwrap()["branch"] == "candidate");
    assert!(has_candidate_branch, "候选分支的评估已归因");

    // 拒绝：显式 reject 后候选不再出现
    let c2 = memory::propose(
        &pool,
        &pid,
        "写并发结论时，只给结论不给顺序。",
        "rule",
        serde_json::json!([{"kind": "user_feedback"}]),
    )
    .await
    .unwrap();
    memory::reject(&pool, &pid, &c2.candidate_id, "评审：与既定方向冲突")
        .await
        .unwrap();
    let picked = memory::select_for_context(&pool, &pid, None, "并发", 10)
        .await
        .unwrap();
    assert!(
        picked
            .iter()
            .all(|cm| !cm.memory.content.contains("只给结论")),
        "被拒绝的候选不进上下文"
    );

    // 回滚：expire 规则 → 新产物回到基线水平 → 复验 flat
    memory::expire(&pool, &pid, mid.as_ref().unwrap())
        .await
        .unwrap();
    let rollback_doc = draft_doc(&pool, dir.path(), &pid, "回滚产物", false).await;
    let after = learning::run_suite(
        &pool,
        dir.path(),
        &pid,
        "suite-growth",
        &rollback_doc,
        "mock",
    )
    .await
    .unwrap();
    assert_eq!(after.verdict, "failed", "回滚后世界回到基线行为");
    let reverify = learning::growth_compare(
        &pool,
        dir.path(),
        &pid,
        "suite-growth",
        &base_doc,
        &rollback_doc,
        "mock",
    )
    .await
    .unwrap();
    assert_eq!(reverify.delta_passed, 0, "复验与基线持平");
    assert_eq!(reverify.verdict, "flat");
    pool.close().await;
}

/// 否定断言（iteration §四 连续性检查）：禁用词出现即失败并计入
/// must_not_violations；干净产物通过。
#[tokio::test]
async fn r5c_must_not_contain_continuity_assertions() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    let p = dir
        .path()
        .join("people")
        .join(&pid)
        .join("evaluations")
        .join("suite-continuity");
    std::fs::create_dir_all(&p).unwrap();
    std::fs::write(
        p.join("suite.json"),
        r#"{"suite_id":"suite-continuity","task_template":"按大纲写第 1 章","cases":[
            {"case_id":"ch01","frozen":true,
             "expected":{"must_contain_sections":["邮戳"],
                         "must_not_contain":["苏棠","信山","137"],
                         "require_citations":false}}]}"#,
    )
    .unwrap();

    // 违规产物：提前出现后续章节的人物与事实
    let bad = app::document::draft_create(
        &pool,
        dir.path(),
        &pid,
        "违规章",
        "# 第一章\n\n邮戳交接。苏棠登场，翻开信山，137 封信。\n",
    )
    .await
    .unwrap();
    let report = learning::run_suite(
        &pool,
        dir.path(),
        &pid,
        "suite-continuity",
        &bad.document_id,
        "mock",
    )
    .await
    .unwrap();
    assert_eq!(report.verdict, "failed");
    assert_eq!(report.failed, 1);
    assert!(
        report.failures.iter().any(|f| f.contains("禁用内容")),
        "失败项指明连续性违规：{:?}",
        report.failures
    );
    let (metrics,): (String,) =
        sqlx::query_as("SELECT metrics_json FROM evaluation_runs WHERE eval_run_id=?")
            .bind(&report.eval_run_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    let m: serde_json::Value = serde_json::from_str(&metrics).unwrap();
    assert_eq!(
        m["checks"]["must_not_violations"], 3,
        "三个禁用词全部计违规"
    );

    // 干净产物：只含本章元素
    let good = app::document::draft_create(
        &pool,
        dir.path(),
        &pid,
        "合规章",
        "# 第一章\n\n邮戳交接，退包上门。\n",
    )
    .await
    .unwrap();
    let ok = learning::run_suite(
        &pool,
        dir.path(),
        &pid,
        "suite-continuity",
        &good.document_id,
        "mock",
    )
    .await
    .unwrap();
    assert_eq!(ok.verdict, "pass", "无禁用词即通过：{:?}", ok.failures);
    pool.close().await;
}
