//! 日志与诊断的集成测试。
//!
//! 依据 `v-people-single-machine-architecture-v1.2.md` §12 的 P6：
//! 「用户可以查看和管理所有本地数据」——出了事要能查。

use vp_storage::diagnostics::{diagnose, read_logs, write_log};
use vp_storage::sqlite::{apply_migrations, open_database};

fn 实例() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let root = dir.path().to_path_buf();
    std::fs::create_dir_all(root.join("data/assets/knowledge")).expect("建资产目录");
    std::fs::write(root.join("data/assets/knowledge/笔记.md"), "内容").expect("写资产");

    let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");
    apply_migrations(&conn).expect("执行迁移");
    drop(conn);
    (dir, root)
}

#[test]
fn 写的日志能读回来() {
    let (_dir, root) = 实例();

    write_log(&root, "info", "应用启动").expect("写日志应当成功");
    write_log(&root, "error", "出了点事").expect("写日志应当成功");

    let 日志 = read_logs(&root, 10).expect("读日志应当成功");

    assert_eq!(日志.len(), 2);
    assert_eq!(日志[0].message, "出了点事", "最近的排在前面");
    assert_eq!(日志[0].level, "error");
    assert_eq!(日志[1].message, "应用启动");
    assert_eq!(日志[1].level, "info");
    assert!(!日志[0].at.is_empty(), "每条日志都要带时刻");
}

#[test]
fn 没有日志时读出空列表() {
    let (_dir, root) = 实例();

    assert!(read_logs(&root, 10).expect("读日志不报错").is_empty());
}

#[test]
fn 日志只带最近的几条() {
    let (_dir, root) = 实例();

    for 序 in 0..5 {
        write_log(&root, "info", &format!("第 {序} 条")).expect("写日志应当成功");
    }

    let 日志 = read_logs(&root, 2).expect("读日志应当成功");

    assert_eq!(日志.len(), 2);
    assert_eq!(日志[0].message, "第 4 条");
}

#[test]
fn 诊断报告说清实例的现状() {
    let (_dir, root) = 实例();
    let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");

    let 报告 = diagnose(&root, &conn, "0.1.0", "local").expect("出诊断报告应当成功");

    assert_eq!(报告.app_version, "0.1.0");
    assert_eq!(报告.provider_id, "local");
    assert_eq!(报告.schema_version, 报告.latest_schema_version, "迁移都应用过了");
    assert_eq!(报告.table_count, 31, "业务表 31 张");
    assert_eq!(报告.asset_files, 1);
    assert!(报告.asset_bytes > 0);
    assert_eq!(报告.backup_count, 0);
    assert!(报告.root.contains("vpeople") || !报告.root.is_empty());
}

#[test]
fn 诊断报告数得出备份数量() {
    let (_dir, root) = 实例();
    let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");
    vp_storage::backup::create_backup(&root, &conn).expect("建备份应当成功");

    let 报告 = diagnose(&root, &conn, "0.1.0", "local").expect("出诊断报告应当成功");

    assert_eq!(报告.backup_count, 1);
}
