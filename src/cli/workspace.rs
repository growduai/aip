//! workspace 命令的输出渲染（人类可读 / --json）。

use crate::app::preflight::PreflightReport;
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
    println!("下一步：aip person create 创建数字人，aip provider add 配置模型，aip presentation studio <人物> init 开始制作");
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
    if let Some(h) = &s.health {
        println!(
            "一致性：FTS {}/{} {} | 对象抽样 {}/{} | 悬空提交 {} | 审计 {} 条",
            h.fts_rows,
            h.chunks_rows,
            if h.fts_consistent {
                "一致"
            } else {
                "不一致!"
            },
            h.objects_files_sampled - h.objects_missing,
            h.objects_files_sampled,
            h.dangling_commits,
            h.audit_events
        );
    }
}

pub fn print_preflight(r: &PreflightReport, json: bool) {
    if json {
        print_ok(serde_json::to_value(r).expect("serialize"), true);
        return;
    }
    println!("迁移预检：{}（只读）", r.root);
    println!(
        "状态：{}",
        if r.ready {
            "可进入副本导入"
        } else {
            "存在待处理项"
        }
    );
    if let Some(path) = &r.legacy_config {
        println!("旧配置：{path}");
    }
    if let Some(path) = &r.identity {
        println!("身份绑定：{path}");
    }
    for item in &r.checks {
        let mark = if item.ok { "OK" } else { "待处理" };
        println!("[{}] {}", mark, item.name);
        println!("  {}", item.detail);
    }
    if r.tasks.is_empty() {
        println!("活跃任务：0");
    } else {
        println!("活跃任务：{}", r.tasks.len());
        for task in &r.tasks {
            println!("  {} {} {}", task.task_id, task.state, task.title);
        }
    }
    println!("提示：预检不改写原目录；迁移导入前先复制旧工作区副本。");
}
