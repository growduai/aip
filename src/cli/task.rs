//! `aip task` 命令渲染（cli.md：create/show/list/resume/cancel）。

use crate::app::task::TaskInfo;
use crate::cli::print_ok;

pub fn print_list(ts: &[TaskInfo], json: bool) {
    if json {
        print_ok(
            serde_json::Value::Array(
                ts.iter()
                    .map(|t| serde_json::to_value(t).expect("serialize"))
                    .collect(),
            ),
            true,
        );
        return;
    }
    if ts.is_empty() {
        println!("（没有任务）");
        return;
    }
    println!(
        "{:<38}  {:<16}  {:<24}  停止原因",
        "任务 ID", "状态", "标题"
    );
    for t in ts {
        println!(
            "{:<38}  {:<16}  {:<24}  {}",
            t.task_id,
            t.state,
            t.title,
            t.stop_reason.as_deref().unwrap_or("-")
        );
    }
}

pub fn print_show(t: &TaskInfo, json: bool) {
    if json {
        print_ok(serde_json::to_value(t).expect("serialize"), true);
        return;
    }
    println!("任务：{}（{}）", t.task_id, t.state);
    println!("标题：{}", t.title);
    println!("目标：{}", t.goal);
    if let Some(r) = &t.stop_reason {
        println!("停止原因：{r}");
    }
    for s in &t.steps {
        // 验证标记（第 4 轮）：checks 全过 → 已验证；有记录未全过 → 验证未全过
        let verify = match &s.verify_result {
            Some(v) => {
                let all_ok = v
                    .get("checks")
                    .and_then(|c| c.as_array())
                    .map(|a| {
                        a.iter()
                            .all(|c| c.get("ok").and_then(|o| o.as_bool()).unwrap_or(false))
                    })
                    .unwrap_or(false);
                if all_ok {
                    "已验证"
                } else {
                    "验证未全过"
                }
            }
            None => "-",
        };
        println!(
            "  #{:<3} {:<10} {:<8}  {}  [{}]",
            s.ordinal, s.kind, s.status, s.output_refs, verify
        );
    }
}

pub fn print_state(task_id: &str, state: &str, json: bool) {
    if json {
        print_ok(
            serde_json::json!({"task_id": task_id, "state": state}),
            true,
        );
        return;
    }
    println!("任务 {} → {}", task_id, state);
}
