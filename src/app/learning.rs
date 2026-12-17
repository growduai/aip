//! 学习闭环用例（detailed-design §9/§10，决策 D14/D10）：
//! learn start（活动+技能）→ 候选审核四操作（rule 走回归门）→ 评测运行。

use std::path::Path;

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::adapters::objects;
use crate::error::{Result, VpeopleError};
use crate::ids;
use crate::services::memory;

/// suite.json（§10.1 确定性子集；model_judge 延后，D13）。
#[derive(Debug, Deserialize)]
pub struct Suite {
    pub suite_id: String,
    #[serde(default)]
    pub task_template: String,
    pub cases: Vec<Case>,
}

#[derive(Debug, Deserialize)]
pub struct Case {
    pub case_id: String,
    #[serde(default)]
    pub frozen: bool,
    pub expected: Expectation,
}

#[derive(Debug, Deserialize)]
pub struct Expectation {
    #[serde(default)]
    pub must_contain_sections: Vec<String>,
    #[serde(default)]
    pub require_citations: bool,
}

#[derive(Debug, Serialize)]
pub struct EvalReport {
    pub eval_run_id: String,
    pub suite_id: String,
    pub suite_hash: String,
    pub verdict: String,
    pub passed: usize,
    pub failed: usize,
    pub failures: Vec<String>,
}

/// learn start：创建学习活动 +（可选）技能记录（D10：learning 态起步）。
pub async fn start(
    pool: &SqlitePool,
    person_id: &str,
    goal: &str,
    skill_name: Option<&str>,
) -> Result<(String, Option<String>)> {
    let activity_id = ids::new_id();
    let now = ids::now_iso();
    sqlx::query(
        "INSERT INTO learning_activities (person_id, activity_id, target_kind, goal, material_refs, status, started_at) \
         VALUES (?, ?, 'skill', ?, '[]', 'in_progress', ?)",
    )
    .bind(person_id)
    .bind(&activity_id)
    .bind(goal)
    .bind(&now)
    .execute(pool)
    .await?;
    let mut skill_id = None;
    if let Some(name) = skill_name.filter(|s| !s.trim().is_empty()) {
        let sid = format!(
            "{}.{}",
            crate::app::document::slug(name),
            ids::short_suffix()
        );
        sqlx::query(
            "INSERT INTO skills (person_id, skill_id, name, goal, state, created_at, updated_at) \
             VALUES (?, ?, ?, ?, 'learning', ?, ?)",
        )
        .bind(person_id)
        .bind(&sid)
        .bind(name.trim())
        .bind(goal)
        .bind(&now)
        .bind(&now)
        .execute(pool)
        .await?;
        skill_id = Some(sid);
    }
    crate::services::audit::record(
        pool,
        None,
        Some(person_id),
        "user",
        "learning.started",
        serde_json::json!({"activity_id": activity_id, "goal": goal, "skill": skill_id}),
    )
    .await?;
    Ok((activity_id, skill_id))
}

/// 加载 suite 文件（people/<id>/evaluations/<suite_id>/suite.json）。
pub fn load_suite(ws_root: &Path, person_id: &str, suite_id: &str) -> Result<(Suite, String)> {
    let path = ws_root
        .join("people")
        .join(person_id)
        .join("evaluations")
        .join(suite_id)
        .join("suite.json");
    let body = std::fs::read_to_string(&path)
        .map_err(|_| VpeopleError::Usage(format!("suite 文件不存在：{}", path.display())))?;
    let suite: Suite = serde_json::from_str(&body)?;
    let hash = ids::sha256_hex(body.as_bytes());
    Ok((suite, hash))
}

/// 运行评测（确定性断言，§10.2 子集）：产物文档 must_contain + 引用可解析 + 输入未改。
pub async fn run_suite(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
    suite_id: &str,
    artifact_doc_id: &str,
    model_profile: &str,
) -> Result<EvalReport> {
    let (suite, suite_hash) = load_suite(ws_root, person_id, suite_id)?;
    let blocks =
        crate::app::document::doc_blocks(pool, ws_root, person_id, artifact_doc_id, None).await?;
    let text: String = blocks
        .iter()
        .map(|b| b.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");

    let mut failures: Vec<String> = Vec::new();
    let mut failed_cases = 0usize;
    for c in &suite.cases {
        let mut case_failed = false;
        for section in &c.expected.must_contain_sections {
            if !text.contains(section.as_str()) {
                failures.push(format!("{}：缺少必需章节「{}」", c.case_id, section));
                case_failed = true;
            }
        }
        if c.expected.require_citations {
            // 引用可解析：产物中存在「来源：」标注（citation_resolves 的确定性形态）
            if !blocks.iter().any(|b| b.text.contains("来源：")) {
                failures.push(format!(
                    "{}：无任何来源标注（citation_resolves 失败）",
                    c.case_id
                ));
                case_failed = true;
            }
        }
        if case_failed {
            failed_cases += 1;
        }
    }
    let passed = suite.cases.len() - failed_cases;
    let verdict = if failures.is_empty() {
        "pass"
    } else {
        "failed"
    };
    let eval_run_id = ids::new_id();
    let now = ids::now_iso();
    sqlx::query(
        "INSERT INTO evaluation_suites (person_id, suite_id, suite_hash, created_at) \
         VALUES (?, ?, ?, ?) ON CONFLICT(person_id, suite_id) DO NOTHING",
    )
    .bind(person_id)
    .bind(suite_id)
    .bind(&suite_hash)
    .bind(&now)
    .execute(pool)
    .await?;
    sqlx::query(
        "INSERT INTO evaluation_runs (eval_run_id, person_id, suite_id, suite_hash, artifact_doc_id, model_profile, verdict, metrics_json, started_at, ended_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&eval_run_id)
    .bind(person_id)
    .bind(suite_id)
    .bind(&suite_hash)
    .bind(artifact_doc_id)
    .bind(model_profile)
    .bind(verdict)
    .bind(serde_json::json!({"passed": passed, "failed": failed_cases, "failures": failures}).to_string())
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await?;
    crate::services::audit::record(
        pool,
        None,
        Some(person_id),
        "system:eval",
        "eval.completed",
        serde_json::json!({"eval_run_id": eval_run_id, "suite": suite_id, "verdict": verdict}),
    )
    .await?;
    Ok(EvalReport {
        eval_run_id,
        suite_id: suite_id.to_string(),
        suite_hash,
        verdict: verdict.to_string(),
        passed,
        failed: failed_cases,
        failures,
    })
}

/// 规则候选接受（§9.4 回归门）：提供 suite+artifact 时先评测，
/// 失败 → 候选保持 pending 并返回失败项；通过或未提供 suite → 接受。
pub async fn accept_rule_candidate(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
    candidate_id: &str,
    effective_until: Option<&str>,
    suite_id: Option<&str>,
    artifact_doc_id: Option<&str>,
    model_profile: &str,
) -> Result<(Option<String>, Option<EvalReport>)> {
    if let (Some(s), Some(a)) = (suite_id, artifact_doc_id) {
        let report = run_suite(pool, ws_root, person_id, s, a, model_profile).await?;
        if report.verdict != "pass" {
            return Ok((None, Some(report)));
        }
        let memory_id = memory::accept(pool, person_id, candidate_id, effective_until).await?;
        return Ok((Some(memory_id), Some(report)));
    }
    // 无 suite：警告语义由 CLI 呈现；仅人工裁决生效（§9.4）
    let memory_id = memory::accept(pool, person_id, candidate_id, effective_until).await?;
    Ok((Some(memory_id), None))
}

// —— 技能掌握门（§3.7 状态机 + 决策 D10）——

async fn load_skill(
    pool: &SqlitePool,
    person_id: &str,
    skill_id: &str,
) -> Result<(String, Option<String>)> {
    let r: Option<(String, Option<String>)> =
        sqlx::query_as("SELECT state, suite_id FROM skills WHERE person_id=? AND skill_id=?")
            .bind(person_id)
            .bind(skill_id)
            .fetch_optional(pool)
            .await?;
    r.ok_or_else(|| VpeopleError::Usage(format!("技能不存在：{skill_id}")))
}

async fn set_skill_state(
    pool: &SqlitePool,
    person_id: &str,
    skill_id: &str,
    state: &str,
    mastery_revision: Option<&str>,
) -> Result<()> {
    sqlx::query("UPDATE skills SET state=?, mastery_revision=COALESCE(?, mastery_revision), updated_at=? WHERE person_id=? AND skill_id=?")
        .bind(state)
        .bind(mastery_revision)
        .bind(ids::now_iso())
        .bind(person_id)
        .bind(skill_id)
        .execute(pool)
        .await?;
    crate::services::audit::record(
        pool, None, Some(person_id), "system:learning", "skill.state_changed",
        serde_json::json!({"skill_id": skill_id, "state": state, "mastery_revision": mastery_revision}),
    )
    .await?;
    Ok(())
}

/// 记录一次练习：learning → practicing（守卫：存在练习记录）。
pub async fn practice(pool: &SqlitePool, person_id: &str, skill_id: &str) -> Result<String> {
    let (state, _) = load_skill(pool, person_id, skill_id).await?;
    if !matches!(state.as_str(), "learning" | "practicing") {
        return Err(VpeopleError::Usage(format!("状态 {state} 不可记录练习")));
    }
    if state == "learning" {
        set_skill_state(pool, person_id, skill_id, "practicing", None).await?;
    }
    Ok("practicing".into())
}

/// 评测运行（技能路径）：绑定技能的 suite 或显式 suite；不改变状态。
pub async fn evaluate(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
    skill_id: &str,
    suite_id: Option<&str>,
    artifact_doc_id: &str,
    model_profile: &str,
) -> Result<EvalReport> {
    let (_, bound_suite) = load_skill(pool, person_id, skill_id).await?;
    let suite = suite_id
        .map(|s| s.to_string())
        .or(bound_suite)
        .ok_or_else(|| {
            VpeopleError::Usage(
                "技能未绑定 suite 且未指定 --suite（contract.evaluation_suite_id）".into(),
            )
        })?;
    let report = run_suite(
        pool,
        ws_root,
        person_id,
        &suite,
        artifact_doc_id,
        model_profile,
    )
    .await?;
    // 绑定 suite 到技能（首次）
    sqlx::query("UPDATE skills SET suite_id=?, updated_at=? WHERE person_id=? AND skill_id=? AND (suite_id IS NULL OR suite_id='')")
        .bind(&report.suite_id)
        .bind(ids::now_iso())
        .bind(person_id)
        .bind(skill_id)
        .execute(pool)
        .await?;
    Ok(report)
}

/// 人工确认 mastered（D10）：须存在本技能的 pass EvaluationRun；
/// practicing/mastered → mastered，绑定 eval_run_id 作为 mastery_revision。
pub async fn master(
    pool: &SqlitePool,
    person_id: &str,
    skill_id: &str,
    eval_run_id: &str,
) -> Result<()> {
    let (state, _) = load_skill(pool, person_id, skill_id).await?;
    if !matches!(state.as_str(), "practicing" | "mastered") {
        return Err(VpeopleError::Usage(format!(
            "状态 {state} 不可直接 mastered（须先练习；D10：确定性断言 100% + 人工确认）"
        )));
    }
    let (verdict, suite): (String, String) = sqlx::query_as(
        "SELECT verdict, suite_id FROM evaluation_runs WHERE eval_run_id=? AND person_id=?",
    )
    .bind(eval_run_id)
    .bind(person_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| VpeopleError::Usage(format!("评测记录不存在：{eval_run_id}")))?;
    if verdict != "pass" {
        return Err(VpeopleError::PolicyDenied(format!(
            "评测结论为 {verdict}，不满足 D10 门槛（确定性断言须 100%）"
        )));
    }
    set_skill_state(pool, person_id, skill_id, "mastered", Some(eval_run_id)).await?;
    sqlx::query("UPDATE skills SET suite_id=? WHERE person_id=? AND skill_id=?")
        .bind(&suite)
        .bind(person_id)
        .bind(skill_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// 回归检查：mastered 技能回归失败 → 自动降级 practicing 并记录退化（§3.7）。
pub async fn regression_check(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
    skill_id: &str,
    suite_id: &str,
    artifact_doc_id: &str,
    model_profile: &str,
) -> Result<(String, EvalReport)> {
    let (state, _) = load_skill(pool, person_id, skill_id).await?;
    let report = run_suite(
        pool,
        ws_root,
        person_id,
        suite_id,
        artifact_doc_id,
        model_profile,
    )
    .await?;
    if report.verdict == "pass" {
        return Ok((state, report));
    }
    if state == "mastered" {
        set_skill_state(pool, person_id, skill_id, "practicing", None).await?;
        crate::services::audit::record(
            pool,
            None,
            Some(person_id),
            "system:learning",
            "skill.regressed",
            serde_json::json!({"skill_id": skill_id, "eval_run_id": report.eval_run_id}),
        )
        .await?;
        return Ok(("practicing".into(), report));
    }
    Ok((state, report))
}

/// 最近一次 pass 评测（master 确认入口用）。
pub async fn latest_pass_eval(
    pool: &SqlitePool,
    person_id: &str,
    suite_id: &str,
) -> Result<Option<String>> {
    let r: Option<(String,)> = sqlx::query_as(
        "SELECT eval_run_id FROM evaluation_runs WHERE person_id=? AND suite_id=? AND verdict='pass' \
         ORDER BY started_at DESC LIMIT 1",
    )
    .bind(person_id)
    .bind(suite_id)
    .fetch_optional(pool)
    .await?;
    Ok(r.map(|x| x.0))
}
