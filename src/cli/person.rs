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
    println!("下一步：vp person show {}", p.person_id);
}

pub fn print_list(ps: &[Person], json: bool) {
    if json {
        print_ok(
            serde_json::Value::Array(
                ps.iter().map(|p| serde_json::to_value(p).expect("serialize")).collect(),
            ),
            true,
        );
        return;
    }
    if ps.is_empty() {
        println!("（还没有数字人；用 vp person create 创建）");
        return;
    }
    println!("{:<38}  {:<12}  {:<8}  {}", "ID", "名称", "状态", "分支");
    for p in ps {
        println!("{:<38}  {:<12}  {:<8}  {}", p.person_id, p.display_name, p.lifecycle_state, p.current_branch);
    }
}

pub fn print_show(p: &Person, json: bool) {
    if json {
        print_ok(crate::core::person::projection(p), true);
        return;
    }
    println!("ID：{}", p.person_id);
    println!("名称：{}", p.display_name);
    println!("简介：{}", p.bio);
    println!("状态：{}", p.lifecycle_state);
    println!("分支：{}", p.current_branch);
    println!("创建于：{}", p.created_at);
}
