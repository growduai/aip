//! person 命令的交互输入与输出渲染（§14）。

use crate::cli::print_ok;
use crate::core::person::Person;
use crate::error::Result;

pub fn prompt_name_bio(name: Option<String>, bio: Option<String>) -> Result<(String, String)> {
    let name = match name {
        Some(n) => n,
        None => prompt("名称：")?,
    };
    let bio = match bio {
        Some(b) => b,
        None => prompt("简介（可留空）：")?,
    };
    Ok((name, bio))
}

fn prompt(label: &str) -> Result<String> {
    use std::io::Write;
    print!("{label}");
    std::io::stdout().flush()?;
    let mut line = String::new();
    std::io::stdin().read_line(&mut line)?;
    Ok(line.trim().to_string())
}

pub fn print_create(p: &Person, json: bool) {
    if json {
        print_ok(serde_json::to_value(p).expect("serialize"), true);
        return;
    }
    println!("已创建数字人");
    println!("  ID：{}", p.person_id);
    println!("  名称：{}", p.display_name);
    println!("下一步：aip person show {}", p.person_id);
}

pub fn print_list(ps: &[Person], json: bool) {
    if json {
        print_ok(
            serde_json::Value::Array(
                ps.iter()
                    .map(|p| serde_json::to_value(p).expect("serialize"))
                    .collect(),
            ),
            true,
        );
        return;
    }
    if ps.is_empty() {
        println!("（还没有数字人；用 aip person create 创建）");
        return;
    }
    println!("{:<38}  {:<12}  {:<8}  分支", "ID", "名称", "状态");
    for p in ps {
        println!(
            "{:<38}  {:<12}  {:<8}  {}",
            p.person_id, p.display_name, p.lifecycle_state, p.current_branch
        );
    }
}

pub fn print_show(p: &Person, json: bool) {
    if json {
        let mut data = crate::core::person::projection(p);
        if let Some(age) = p.age {
            data["age"] = age.into();
        }
        print_ok(data, true);
        return;
    }
    println!("ID：{}", p.person_id);
    println!("名称：{}", p.display_name);
    println!("简介：{}", p.bio);
    if let Some(g) = &p.gender {
        println!("性别：{g}")
    }
    if let Some(m) = &p.birth_month {
        println!("出生年月：{m}")
    }
    if let Some(age) = p.age {
        println!("年龄：{age} 岁")
    }
    println!("状态：{}", p.lifecycle_state);
    println!("分支：{}", p.current_branch);
    println!("创建于：{}", p.created_at);
}

pub fn print_commit(commit_id: &str, json: bool) {
    if json {
        print_ok(serde_json::json!({"commit_id": commit_id}), true);
        return;
    }
    println!("已提交：{commit_id}");
}

pub fn print_branch_created(name: &str, head: &str, json: bool) {
    if json {
        print_ok(serde_json::json!({"branch": name, "head": head}), true);
        return;
    }
    println!("分支已创建：{name}（指向 {head}）");
}

pub fn print_checkout(name: &str, json: bool) {
    if json {
        print_ok(serde_json::json!({"branch": name}), true);
        return;
    }
    println!("已切换分支：{name}");
}

pub fn print_branches(rows: &[(String, String)], current: &str, json: bool) {
    if json {
        print_ok(
            serde_json::Value::Array(
                rows.iter()
                    .map(|(name, head)| serde_json::json!({"name": name, "head": head, "current": name == current}))
                    .collect(),
            ),
            true,
        );
        return;
    }
    for (name, head) in rows {
        let cur = if name == current { " ←" } else { "" };
        println!("{name}{cur}  {head}");
    }
}

pub fn print_history(log: &[crate::core::timeline::CommitSummary], json: bool) {
    if json {
        print_ok(
            serde_json::Value::Array(
                log.iter()
                    .map(|c| serde_json::to_value(c).expect("serialize"))
                    .collect(),
            ),
            true,
        );
        return;
    }
    for c in log {
        println!(
            "{}  {}  [{}]  {}",
            &c.commit_id[..19.min(c.commit_id.len())],
            c.committed_at,
            c.author,
            c.message
        );
    }
}

pub fn print_tree_diff(
    a: &str,
    b: &str,
    d: &[(String, &'static str, Option<String>, Option<String>)],
    json: bool,
) {
    if json {
        print_ok(
            serde_json::json!({"a": a, "b": b, "changes": d
                .iter()
                .map(|(p, k, o, n)| serde_json::json!({"path": p, "kind": k, "old": o, "new": n}))
                .collect::<Vec<_>>()}),
            true,
        );
        return;
    }
    println!("差异 {a} → {b}（{} 项）", d.len());
    for (p, k, o, n) in d {
        println!(
            "{k:<9} {p}  {} → {}",
            o.as_deref().unwrap_or("-"),
            n.as_deref().unwrap_or("-")
        );
    }
}

pub fn print_tagged(name: &str, commit: &str, json: bool) {
    if json {
        print_ok(serde_json::json!({"tag": name, "commit": commit}), true);
        return;
    }
    println!("标签 {name} → {commit}");
}

pub fn print_fsck(problems: &[String], json: bool) {
    if json {
        print_ok(
            serde_json::json!({"problems": problems, "ok": problems.is_empty()}),
            true,
        );
        return;
    }
    if problems.is_empty() {
        println!("fsck：通过（无问题）");
    } else {
        for p in problems {
            println!("✗ {p}");
        }
    }
}

pub fn print_merge(commit_id: &str, conflicts: &[(String, String)], json: bool) {
    if json {
        print_ok(
            serde_json::json!({"commit_id": commit_id, "conflicts": conflicts}),
            true,
        );
        return;
    }
    if commit_id.is_empty() {
        println!("合并未完成，冲突如下（路径 → 类型）：");
        for (p, k) in conflicts {
            println!("  {p}  [{k}]");
        }
        println!("裁决：--decision {p}=ours|theirs", p = conflicts[0].0);
    } else {
        println!("合并完成：双父提交 {commit_id}");
    }
}
