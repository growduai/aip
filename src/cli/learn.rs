//! `vp learn` / `vp skill` / `vp evaluate` 渲染（cli.md）。

use crate::app::learning::EvalReport;
use crate::cli::print_ok;
use crate::services::memory::MemoryCandidate;

pub fn print_candidates(cs: &[MemoryCandidate], json: bool) {
    if json {
        print_ok(
            serde_json::Value::Array(
                cs.iter()
                    .map(|c| serde_json::to_value(c).expect("serialize"))
                    .collect(),
            ),
            true,
        );
        return;
    }
    if cs.is_empty() {
        println!("（没有待审候选）");
        return;
    }
    for c in cs {
        println!("{}  [{}]  {}", c.candidate_id, c.category, c.content);
        println!("  来源：{}", c.source_refs.to_string());
    }
    println!("审核：vp learn review <candidate-id>");
}

pub fn print_review_done(
    candidate_id: &str,
    decision: &str,
    memory_id: Option<&str>,
    report: Option<&EvalReport>,
    json: bool,
) {
    if json {
        print_ok(
            serde_json::json!({"candidate_id": candidate_id, "decision": decision,
                               "memory_id": memory_id, "eval": report}),
            true,
        );
        return;
    }
    match decision {
        "accept" => {
            if let Some(r) = report {
                println!(
                    "回归门：{}（pass {}/failed {}）",
                    r.verdict, r.passed, r.failed
                );
            } else {
                println!("（未提供回归 suite；仅人工裁决生效）");
            }
            match memory_id {
                Some(m) => println!("候选已生效 → 记忆 {m}"),
                None => println!("回归未通过：候选保持待激活；失败项见上"),
            }
        }
        "reject" => println!("候选已拒绝：{candidate_id}"),
        "edit" => println!("候选已编辑：{candidate_id}（再次 review 走 accept）"),
        _ => println!("已处理：{candidate_id}"),
    }
}

pub fn print_eval(r: &EvalReport, json: bool) {
    if json {
        print_ok(serde_json::to_value(r).expect("serialize"), true);
        return;
    }
    println!(
        "评测：{}（{}）→ {}",
        r.suite_id,
        &r.suite_hash[..12],
        r.verdict
    );
    println!("通过 {} / 失败 {}", r.passed, r.failed);
    for f in &r.failures {
        println!("  ✗ {f}");
    }
}

pub fn print_started(activity_id: &str, skill_id: &Option<String>, json: bool) {
    if json {
        print_ok(
            serde_json::json!({"activity_id": activity_id, "skill_id": skill_id}),
            true,
        );
        return;
    }
    println!("学习活动：{activity_id}（in_progress）");
    if let Some(s) = skill_id {
        println!("技能：{s}（learning）");
    }
}
