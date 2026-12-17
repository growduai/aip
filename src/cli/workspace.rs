//! workspace 命令的输出渲染（人类可读 / --json）。

use crate::app::workspace::{InitOutcome, WorkspaceStatus};
use crate::cli::print_ok;

pub fn print_init(out: &InitOutcome, json: bool) {
    if json {
        print_ok(serde_json::to_value(out).expect("serialize"), true);
        return;
    }
    println!("工作区已初始化：{}", out.root);
    println!("schema 版本：{}", out.schema_version);
    if out.adopted {
        println!("（接管既有工作区，未覆盖任何数据）");
    }
    println!("下一步：vp model configure 创建模型配置（尚不可用）；vp person create 创建数字人");
}

pub fn print_status(s: &WorkspaceStatus, json: bool) {
    if json {
        print_ok(serde_json::to_value(s).expect("serialize"), true);
        return;
    }
    println!("工作区：{}", s.root);
    println!(
        "初始化：是（schema 版本 {}）",
        s.schema_version.unwrap_or(0)
    );
    println!("Person 数量：{}", s.people_count.unwrap_or(0));
    if s.missing_dirs.is_empty() {
        println!("目录结构：完整");
    } else {
        println!("缺失目录：{}", s.missing_dirs.join(", "));
    }
}
