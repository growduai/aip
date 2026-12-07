//! 日志与诊断的集成测试。
//!
//! 依据 `docs/v-people-single-machine-architecture-v1.2.md` §12 的 P6：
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
    assert_eq!(报告.table_count, 36, "业务表 36 张");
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

#[test]
fn 日志超过上限会轮转() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let root = dir.path();

    // 写一个超大的当天日志：写下一条就该轮转了。
    let 日志目录 = root.join("data/logs");
    std::fs::create_dir_all(&日志目录).expect("建日志目录");
    let 日期 = chrono::Utc::now().format("%Y-%m-%d").to_string();
    let 当前 = 日志目录.join(format!("vpeople-{日期}.log"));
    std::fs::write(&当前, vec![b'x'; (vp_storage::diagnostics::单文件上限 + 1) as usize])
        .expect("写大日志");

    write_log(root, "info", "轮转之后的一条").expect("写日志应当成功");

    let 轮转件 = 日志目录.join(format!("vpeople-{日期}-1.log"));
    assert!(轮转件.exists(), "超上限的日志要轮转成带序号的");
    assert!(
        当前.exists(),
        "轮转之后要开一个新的当天日志"
    );
}

#[test]
fn 旧日志只留固定份数() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let root = dir.path();
    let 日志目录 = root.join("data/logs");
    std::fs::create_dir_all(&日志目录).expect("建日志目录");

    // 造一堆旧日志。
    for 序号 in 0..(vp_storage::diagnostics::保留份数 + 5) {
        std::fs::write(
            日志目录.join(format!("vpeople-2020-01-{:02}.log", 序号)),
            "旧日志",
        )
        .expect("写旧日志");
    }

    write_log(root, "info", "新的一条").expect("写日志应当成功");

    let 剩下 = std::fs::read_dir(&日志目录)
        .expect("读日志目录")
        .filter_map(|项| 项.ok())
        .filter(|项| {
            项.path()
                .file_name()
                .and_then(|名| 名.to_str())
                .map(|名| 名.starts_with("vpeople-"))
                .unwrap_or(false)
        })
        .count();

    assert!(
        剩下 <= vp_storage::diagnostics::保留份数 + 1,
        "旧日志要清掉，剩下 {剩下} 份"
    );
}
