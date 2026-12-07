//! 实例初始化的集成测试。
//!
//! 对应 P0 验收：首次启动创建一个 v-people，数据库和数据目录自动初始化，
//! 重启后数据仍在。

use vp_storage::bootstrap::{ensure_instance, InstanceInfo};
use vp_storage::sqlite::{open_database, user_tables};

/// docs/kernel.md §11 规定的数据目录结构。
const EXPECTED_DIRECTORIES: &[&str] = &[
    "data",
    "data/works",
    "data/assets",
    "data/assets/imports",
    "data/assets/knowledge",
    "data/assets/voices",
    "data/assets/visuals",
    "data/assets/images",
    "data/assets/audio",
    "data/assets/video",
    "data/assets/artifacts",
    "data/models",
    "data/backups",
    "data/logs",
    "data/temp",
    "config",
];

#[test]
fn 首次启动创建完整的数据目录结构() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let root = dir.path().join("instance");

    ensure_instance(&root, "Growdu").expect("初始化实例");

    for relative in EXPECTED_DIRECTORIES {
        assert!(
            root.join(relative).is_dir(),
            "缺少目录 {relative}"
        );
    }
}

#[test]
fn 首次启动创建数据库() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let root = dir.path().join("instance");

    let info = ensure_instance(&root, "Growdu").expect("初始化实例");

    assert!(
        root.join("data/vpeople.sqlite").is_file(),
        "数据库文件应当被创建"
    );
    assert_eq!(
        info.schema_version,
        vp_storage::sqlite::migrations()
            .last()
            .expect("有内置迁移")
            .version,
        "schema 版本要停在最后一个迁移上"
    );
}

#[test]
fn 首次启动创建一个数字人() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let root = dir.path().join("instance");

    let info = ensure_instance(&root, "Growdu").expect("初始化实例");

    assert!(info.person_created, "首次启动应当创建数字人");
    assert!(!info.person_id.is_empty());
    assert_eq!(info.display_name, "Growdu");

    let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM v_people", [], |row| row.get(0))
        .expect("统计数字人数量");
    assert_eq!(count, 1, "首次启动后应当恰好有一个数字人");
}

#[test]
fn 再次启动不会重复创建数字人() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let root = dir.path().join("instance");

    let first = ensure_instance(&root, "Growdu").expect("首次初始化");
    let second = ensure_instance(&root, "Growdu").expect("再次初始化");

    assert!(first.person_created);
    assert!(!second.person_created, "再次启动不得重复创建数字人");
    assert_eq!(first.person_id, second.person_id, "数字人标识必须稳定");
    assert_eq!(first.instance_id, second.instance_id, "实例标识必须稳定");
}

#[test]
fn 再次启动后表结构不被重复应用() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let root = dir.path().join("instance");

    ensure_instance(&root, "Growdu").expect("首次初始化");
    ensure_instance(&root, "Growdu").expect("再次初始化");

    let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");
    assert_eq!(user_tables(&conn).len(), 36, "重复启动不得产生额外表");
}

#[test]
fn 空的显示名被拒绝() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let root = dir.path().join("instance");

    assert!(
        ensure_instance(&root, "  ").is_err(),
        "数字人必须有显示名"
    );
}

#[test]
fn 初始化结果可以被读回() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let root = dir.path().join("instance");

    let info = ensure_instance(&root, "Growdu").expect("初始化实例");
    let again = ensure_instance(&root, "Growdu").expect("再次初始化");

    assert_eq!(again.person_id, info.person_id);
    assert_eq!(again.instance_id, info.instance_id);
    assert_eq!(again.schema_version, info.schema_version);
}

#[test]
fn 初始化函数返回结构化信息() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let root = dir.path().join("instance");

    let info: InstanceInfo = ensure_instance(&root, "Growdu").expect("初始化实例");

    assert_eq!(info.root, root);
    assert!(info.person_created);
}

#[cfg(unix)]
#[test]
fn 实例目录只有本人能访问() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().expect("创建临时目录");
    let root = dir.path().to_path_buf();
    ensure_instance(&root, "v-people").expect("初始化实例");

    for 目录 in [&root, &root.join("data"), &root.join("config")] {
        let 元 = std::fs::metadata(目录).expect("读目录信息");
        let 权限 = 元.permissions().mode() & 0o777;
        assert_eq!(
            权限, 0o700,
            "{} 只有本人能访问，实际是 {权限:o}",
            目录.display()
        );
    }
}
