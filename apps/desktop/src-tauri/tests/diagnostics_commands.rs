//! 桌面端诊断命令与升级前自动备份的集成测试。
//!
//! 依据 `docs/v-people-single-machine-architecture-v1.2.md` §12 的 P6：
//! 「用户可以查看和管理所有本地数据」「应用升级不破坏用户数据」。

mod common;

use v_people_desktop_lib::diagnostics::{get_diagnostics_of, list_logs_of};

#[test]
fn 诊断报告说清实例现状() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let 报告 = get_diagnostics_of(&state).expect("出诊断报告应当成功");

    assert_eq!(报告.app_version, env!("CARGO_PKG_VERSION"));
    assert_eq!(报告.provider_id, "local");
    assert_eq!(报告.table_count, 36, "业务表 36 张");
    assert_eq!(
        报告.schema_version, 报告.latest_schema_version,
        "迁移都应用过了"
    );
    assert!(报告.root.contains(root.path().to_string_lossy().as_ref()));
}

#[test]
fn 日志能列出来() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let 日志 = list_logs_of(&state, 50).expect("读日志应当成功");

    assert!(日志.iter().all(|条目| !条目.message.is_empty()));
}

#[test]
fn 有待应用的迁移时启动会先自动备份() {
    let root = tempfile::tempdir().expect("创建临时目录");

    // 造一个「升级前的老实例」：只应用初始迁移，
    // schema 版本停在 1，等着应用升级时补上迁移 002。
    let 数据库 = root.path().join("data/vpeople.sqlite");
    std::fs::create_dir_all(root.path().join("data")).expect("建数据目录");
    let conn = vp_storage::sqlite::open_database(&数据库).expect("打开数据库");
    conn.execute_batch(vp_storage::sqlite::migrations()[0].sql)
        .expect("应用初始迁移");
    conn.execute(
        "INSERT INTO app_meta (key, value, updated_at)
         VALUES ('schema_version', '1', '2026-11-28T00:00:00Z')",
        [],
    )
    .expect("记下 schema 版本");
    drop(conn);

    // 重新打开：应当先备份再迁移。
    let state = v_people_desktop_lib::AppState::open(root.path(), "v-people").expect("打开实例");

    let 报告 = get_diagnostics_of(&state).expect("出诊断报告应当成功");
    assert_eq!(
        报告.backup_count, 1,
        "有待应用的迁移时应当自动备份一份"
    );
    assert_eq!(
        报告.schema_version, 报告.latest_schema_version,
        "备份之后迁移照常应用"
    );
}
