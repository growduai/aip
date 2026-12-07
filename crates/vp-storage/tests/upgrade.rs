//! 升级与迁移失败时的恢复路径。
//!
//! 依据 `docs/v-people-single-machine-architecture-v1.2.md` §10.3：
//! 「迁移失败时保留原数据库并提供恢复路径」。
//!
//! 两件事都要成立：数据是好的（回滚），以及用户知道下一步做什么。

use vp_storage::backup::create_backup;
use vp_storage::bootstrap::ensure_instance;
use vp_storage::sqlite::{apply_migration_list, current_schema_version, migrations, open_database};

/// 造一个「迁移会失败」的实例：数据库停在 v1，但 `tasks` 表已经有
/// `execution_options` 列——迁移 2 要再加一次同名列，会失败。
fn 会失败的实例() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let root = dir.path().to_path_buf();
    std::fs::create_dir_all(root.join("data")).expect("建数据目录");

    let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");
    // 只应用迁移 1，停在旧版本上。
    apply_migration_list(&conn, &migrations()[..1]).expect("应用迁移 1");
    // 埋雷：这一列迁移 2 还要再加一次。
    conn.execute("ALTER TABLE tasks ADD COLUMN execution_options TEXT", [])
        .expect("埋雷");
    drop(conn);

    (dir, root)
}

#[test]
fn 迁移失败时原库停在旧版本() {
    let (_dir, root) = 会失败的实例();

    let 结果 = ensure_instance(&root, "v-people");

    assert!(结果.is_err(), "迁移失败就该报错");
    let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");
    assert_eq!(
        current_schema_version(&conn).expect("读版本"),
        1,
        "迁移失败要回滚，库要停在旧版本上"
    );
}

#[test]
fn 迁移失败要说清数据是好的() {
    let (_dir, root) = 会失败的实例();

    let 错误 = ensure_instance(&root, "v-people")
        .unwrap_err()
        .to_string();

    assert!(
        错误.contains("回滚"),
        "要告诉用户数据没坏：{错误}"
    );
}

#[test]
fn 迁移失败时要指出该回哪份备份() {
    let (_dir, root) = 会失败的实例();

    // 放一份备份在实例里：升级前的自动备份就是这样的。
    let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");
    let 备份 = create_backup(&root, &conn).expect("建备份");
    drop(conn);

    let 错误 = ensure_instance(&root, "v-people")
        .unwrap_err()
        .to_string();

    assert!(
        错误.contains(&备份.path),
        "要说清该回哪份备份：{错误}"
    );
}

#[test]
fn 没有备份时也不能装作没事() {
    let (_dir, root) = 会失败的实例();

    let 错误 = ensure_instance(&root, "v-people")
        .unwrap_err()
        .to_string();

    assert!(
        错误.contains("备份"),
        "没有备份也要说清楚：{错误}"
    );
}
