//! 学习闭环用例（detailed-design §9/§10，决策 D14/D10）：
//! learn start（活动+技能）→ 候选审核四操作（rule 走回归门）→ 评测运行。

use std::path::Path;

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::adapters::objects;
use crate::error::{AipError, Result};
use crate::ids;
use crate::services::conversation;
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
    /// 否定断言（连续性检查）：产物文本不得出现的词（如后续章节才登场的人物/事实）
    #[serde(default)]
    pub must_not_contain: Vec<String>,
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
    super::capability::ensure_person_feature(pool, person_id, "aip.learning").await?;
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
        .map_err(|_| AipError::Usage(format!("suite 文件不存在：{}", path.display())))?;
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
    let mut must_not_violations = 0usize;
    for c in &suite.cases {
        let mut case_failed = false;
        for section in &c.expected.must_contain_sections {
            if !text.contains(section.as_str()) {
                failures.push(format!("{}：缺少必需章节「{}」", c.case_id, section));
                case_failed = true;
            }
        }
        // 否定断言（iteration §四 连续性检查）：禁用词出现即失败
        for term in &c.expected.must_not_contain {
            if text.contains(term.as_str()) {
                failures.push(format!(
                    "{}：出现禁用内容「{}」（连续性违规）",
                    c.case_id, term
                ));
                case_failed = true;
                must_not_violations += 1;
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
    // 评测三项分记（第 5 轮，iteration.md §五）：标记存在 / 引用可解析形态 /
    // 证据支持结论（需证据链比对——本轮未实现，显式 pending 不冒充）；
    // 并绑定分支与 Person commit（评估可归因）。
    let marker_present = text.contains("来源：");
    let citations = scan_citations(&text);
    let citations_parsed = citations.iter().filter(|(_, rev, _)| *rev > 0).count();
    let (branch,): (String,) =
        sqlx::query_as("SELECT current_branch FROM people WHERE person_id=?")
            .bind(person_id)
            .fetch_one(pool)
            .await?;
    let head = crate::core::timeline::head(pool, person_id, &branch).await?;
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
    .bind(
        serde_json::json!({
            "passed": passed, "failed": failed_cases, "failures": failures,
            "checks": {
                "marker_present": marker_present,
                "citations_parsed": citations_parsed,
                "citations_total": citations.len(),
                "must_not_violations": must_not_violations,
                "evidence_support": "pending",
            },
            "branch": branch,
            "person_commit": head,
        })
        .to_string(),
    )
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

/// 成长对照报告（detailed-design §9.2 第 5 轮）。
#[derive(Debug, Serialize)]
pub struct GrowthReport {
    pub baseline: EvalReport,
    pub candidate: EvalReport,
    pub delta_passed: i64,
    /// improved / regressed / flat
    pub verdict: String,
}

/// 分支对照（iteration.md §二 第 5 轮）：同一 suite 对基线产物与候选产物
/// 各跑一次评测（评估行各自绑定当时分支与 commit），产出 delta 与 verdict。
/// 「未参与学习的样本比较分支」的确定性形态——样本由调用方冻结，本函数
/// 只做对照与归因。
pub async fn growth_compare(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
    suite_id: &str,
    artifact_baseline: &str,
    artifact_candidate: &str,
    model_profile: &str,
) -> Result<GrowthReport> {
    let baseline = run_suite(
        pool,
        ws_root,
        person_id,
        suite_id,
        artifact_baseline,
        model_profile,
    )
    .await?;
    let candidate = run_suite(
        pool,
        ws_root,
        person_id,
        suite_id,
        artifact_candidate,
        model_profile,
    )
    .await?;
    let delta_passed = candidate.passed as i64 - baseline.passed as i64;
    let verdict = if delta_passed > 0 {
        "improved"
    } else if delta_passed < 0 {
        "regressed"
    } else {
        "flat"
    };
    crate::services::audit::record(
        pool,
        None,
        Some(person_id),
        "user",
        "growth.compared",
        serde_json::json!({"suite": suite_id, "delta_passed": delta_passed, "verdict": verdict}),
    )
    .await?;
    Ok(GrowthReport {
        baseline,
        candidate,
        delta_passed,
        verdict: verdict.to_string(),
    })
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
    r.ok_or_else(|| AipError::Usage(format!("技能不存在：{skill_id}")))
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
        return Err(AipError::Usage(format!("状态 {state} 不可记录练习")));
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
            AipError::Usage(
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
        return Err(AipError::Usage(format!(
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
    .ok_or_else(|| AipError::Usage(format!("评测记录不存在：{eval_run_id}")))?;
    if verdict != "pass" {
        return Err(AipError::PolicyDenied(format!(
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

// —— 评测自动化闭环（§10 自动执行路径，G1–G8 指标数据生产线）——

/// 从产物文本中解析引用标注：（来源：<source_id>@rev<N>）或（来源：<sid>@rev<N> span <S>-<E>）。
/// 确定性检查（D13）：引用可解析 = source 存在且 span 落在原文内。
fn scan_citations(text: &str) -> Vec<(String, i64, Option<(usize, usize)>)> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(p) = rest.find("来源：") {
        let seg = &rest[p + "来源：".len()..];
        let end = seg
            .find('）')
            .or_else(|| seg.find(')'))
            .unwrap_or(seg.len());
        let token = &seg[..end.min(seg.len())];
        let mut parts = token.split_whitespace();
        if let Some(head) = parts.next() {
            if let Some((sid, rev)) = head.split_once("@rev") {
                let rev = rev.parse().unwrap_or(0);
                let span = parts.next().and_then(|sp| {
                    let sp = sp.strip_prefix("span")?;
                    let mut it = sp.trim().split('-');
                    Some((
                        it.next()?.parse::<usize>().ok()?,
                        it.next()?.parse::<usize>().ok()?,
                    ))
                });
                out.push((sid.to_string(), rev, span));
            }
        }
        rest = &seg[end.min(seg.len())..];
    }
    out
}

/// 引用指标：解析成功数 / 总数 + 失败明细（引用正确率的确定性分母分子）。
pub async fn citation_metrics(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
    text: &str,
) -> Result<(usize, usize, Vec<String>)> {
    let cits = scan_citations(text);
    let mut resolved = 0usize;
    let mut fails = Vec::new();
    for (sid, _rev, span) in &cits {
        // 引用解析回退链：source_id 精确 → rel_path 精确 → source_id 前缀
        // （真实模型走工具拿到的是 source_id；文件名形式如 meeting.md 也可解析）
        let mut src: Option<(String,)> = sqlx::query_as(
            "SELECT original_hash FROM knowledge_sources WHERE person_id=? AND source_id=?",
        )
        .bind(person_id)
        .bind(sid)
        .fetch_optional(pool)
        .await?;
        if src.is_none() {
            src = sqlx::query_as(
                "SELECT original_hash FROM knowledge_sources WHERE person_id=? AND rel_path=?",
            )
            .bind(person_id)
            .bind(sid)
            .fetch_optional(pool)
            .await?;
        }
        if src.is_none() {
            src = sqlx::query_as(
                "SELECT original_hash FROM knowledge_sources WHERE person_id=? AND source_id LIKE ?",
            )
            .bind(person_id)
            .bind(format!("{sid}.%"))
            .fetch_optional(pool)
            .await?;
        }
        let Some((original_hash,)) = src else {
            fails.push(format!("引用的来源不存在：{sid}"));
            continue;
        };
        if let Some((s, e)) = span {
            let bytes = objects::read_object(ws_root, &original_hash).await?;
            if *e > bytes.len() || e <= s {
                fails.push(format!(
                    "引用 span 越界：{sid} {s}..{e}（原文 {} 字节）",
                    bytes.len()
                ));
                continue;
            }
            if bytes[*s..*e].is_empty() {
                fails.push(format!("引用 span 为空：{sid} {s}..{e}"));
                continue;
            }
        }
        resolved += 1;
    }
    Ok((resolved, cits.len(), fails))
}

#[derive(Debug, Serialize)]
pub struct AutoEvalReport {
    pub eval: EvalReport,
    pub draft_document_id: String,
    pub task_run_id: String,
    pub metrics: serde_json::Value,
}

/// 自动评测（§10 全流程）：suite.task_template 经对话管线真实执行
/// （模型 + 工具循环 → 草稿）→ 确定性断言 → 指标绑定四元组落库。
/// adapter/model 由编排层按 profile 解析后传入。
pub async fn run_auto_evaluation(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
    suite_id: &str,
    adapter: &std::sync::Arc<dyn crate::ports::chat_model::ChatModel>,
    model_profile: &str,
    model_ref: &str,
    timeout_hint: &str,
) -> Result<AutoEvalReport> {
    let (suite, _suite_hash) = load_suite(ws_root, person_id, suite_id)?;
    let started = ids::now_iso();

    // 1. 任务执行：对话管线 + 工具循环（真实模型或脚本化模型）
    let conv = conversation::create(
        pool,
        person_id,
        model_profile,
        &crate::app::chat::m0_policy_hash(),
    )
    .await?;
    // 授权文档清单直接注入（评测器已知数据；消除「发现」步骤的失败面）
    let docs: Vec<(String, i64)> = sqlx::query_as(
        "SELECT document_id, current_revision FROM documents \
         WHERE person_id=? AND status='active' AND rel_path NOT LIKE 'documents/drafts%'",
    )
    .bind(person_id)
    .fetch_all(pool)
    .await?;
    let mut inventory = String::new();
    for (id, rev) in &docs {
        inventory.push_str(&format!("- {id} @ rev {rev}\n"));
    }
    let prompt = format!(
        "{}\n\n已授权文档清单（直接用这些 id 读取全文，不要用关键词检索去发现文档）：\n{}\n执行流程（严格按序）：\n1. 对清单中每个文档调用 document.read_revision {{\"document_id\": \"<id>\", \"revision\": <rev>}} 读取全文块——块自带 span 字节偏移；每个文档最多读取一次，全部读完立即进入步骤 2，不要反复回读；\n2. 按上方任务模板给出的产物形式、分节、来源标注与字数要求起草（模板未指定分节时，默认分「决策」「行动项」「待确认」三节）；每条事实后标注（来源：<document_id>@rev<revision> span <块span起>-<块span止>），数字/日期/人名逐字取自块文本；\n3. 语料中没有的信息不编造，按任务模板要求的位置标注「待确认」或「待定」并注明来源缺失；\n4. 最后调用 draft.create 创建草稿并报告其 document_id。\n注意：knowledge.search 仅作辅助；若某检索词无结果，换词重试不得超过一次，然后直接转步骤 1。",
        suite.task_template,
        inventory
    );
    // 评测模式下不流式渲染；静默 sink（采集由 chat_turn 内部缓冲完成）
    let mut sink = |_: String| {};
    let out =
        crate::app::chat::chat_turn(ws_root, pool, adapter, model_ref, &conv, &prompt, &mut sink)
            .await?;

    // 2. 捕获本回合产出的草稿（run 期间创建的最新 draft）
    let draft: Option<(String,)> = sqlx::query_as(
        "SELECT dr.document_id FROM document_revisions dr          JOIN documents d ON d.person_id=dr.person_id AND d.document_id=dr.document_id          WHERE dr.person_id=? AND dr.created_at >= ? AND dr.origin='import'            AND d.rel_path LIKE 'documents/drafts%'          ORDER BY dr.created_at DESC LIMIT 1",
    )
    .bind(person_id)
    .bind(&started)
    .fetch_optional(pool)
    .await?;
    let Some((draft_document_id,)) = draft else {
        // 兜底（联调教训：部分模型内联作答而非调用 draft.create）：
        // 最终回复非空时自动存为评测草稿，仍走完整断言链
        if out.reply.trim().chars().count() < 200 {
            return Err(AipError::Usage(
                "任务未产出草稿且最终回复过短（模型未调用 draft.create）；评测中止".into(),
            ));
        }
        let o = crate::app::document::draft_create(
            pool,
            ws_root,
            person_id,
            "eval-auto-final",
            &out.reply,
        )
        .await?;
        eprintln!(
            "[eval-auto] 模型未调用 draft.create，已将最终回复存为草稿 {}",
            o.document_id
        );
        let draft_document_id = o.document_id;
        // 下面的断言直接使用该草稿
        let eval = run_suite(
            pool,
            ws_root,
            person_id,
            suite_id,
            &draft_document_id,
            model_profile,
        )
        .await?;
        let blocks = doc_blocks(pool, ws_root, person_id, &draft_document_id, None).await?;
        let text: String = blocks
            .iter()
            .map(|b| b.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let (citations_resolved, citations_total, citation_fails) =
            citation_metrics(pool, ws_root, person_id, &text).await?;
        let completion = if eval.verdict == "pass" && citation_fails.is_empty() {
            1.0
        } else {
            0.0
        };
        let metrics = serde_json::json!({
            "task_run_id": out.run_id,
            "completion_rate": completion,
            "sections_passed": eval.passed,
            "sections_failed": eval.failed,
            "citations_total": citations_total,
            "citations_resolved": citations_resolved,
            "citation_ratio": if citations_total == 0 { serde_json::Value::Null } else {
                serde_json::json!(citations_resolved as f64 / citations_total as f64)
            },
            "citation_failures": citation_fails,
            "draft_source": "final_reply_fallback",
        });
        sqlx::query(
            "UPDATE evaluation_runs SET artifact_doc_id=?, metrics_json=? WHERE eval_run_id=?",
        )
        .bind(&draft_document_id)
        .bind(metrics.to_string())
        .bind(&eval.eval_run_id)
        .execute(pool)
        .await?;
        return Ok(AutoEvalReport {
            eval,
            draft_document_id,
            task_run_id: out.run_id,
            metrics,
        });
    };

    // 3. 确定性断言 + 引用指标
    let eval = run_suite(
        pool,
        ws_root,
        person_id,
        suite_id,
        &draft_document_id,
        model_profile,
    )
    .await?;
    let blocks = doc_blocks(pool, ws_root, person_id, &draft_document_id, None).await?;
    let text: String = blocks
        .iter()
        .map(|b| b.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let (citations_resolved, citations_total, citation_fails) =
        citation_metrics(pool, ws_root, person_id, &text).await?;

    let completion = if eval.verdict == "pass" && citation_fails.is_empty() {
        1.0
    } else {
        0.0
    };
    let metrics = serde_json::json!({
        "task_run_id": out.run_id,
        "completion_rate": completion,
        "sections_passed": eval.passed,
        "sections_failed": eval.failed,
        "citations_total": citations_total,
        "citations_resolved": citations_resolved,
        "citation_ratio": if citations_total == 0 { serde_json::Value::Null } else {
            serde_json::json!(citations_resolved as f64 / citations_total as f64)
        },
        "citation_failures": citation_fails,
        "timeout_hint": timeout_hint,
    });
    sqlx::query("UPDATE evaluation_runs SET artifact_doc_id=?, metrics_json=? WHERE eval_run_id=?")
        .bind(&draft_document_id)
        .bind(metrics.to_string())
        .bind(&eval.eval_run_id)
        .execute(pool)
        .await?;

    Ok(AutoEvalReport {
        eval,
        draft_document_id,
        task_run_id: out.run_id,
        metrics,
    })
}

// doc_blocks 由 document 模块复用（避免循环依赖：此处只调用其 pub 接口）
use crate::app::document::doc_blocks;
