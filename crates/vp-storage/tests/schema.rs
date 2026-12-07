//! SQLite schema 与迁移执行器的集成测试。
//!
//! 对应 `docs/kernel.md` §6.1（36 张核心表）与 §6.2（ER 关系），
//! 以及 `docs/v-people-single-machine-architecture-v1.2.md` §6.1（数据库原则）。

use std::collections::BTreeSet;

use vp_storage::sqlite::{
    migrations,apply_migrations, open_database, user_tables};

/// docs/kernel.md §6.1 规定的核心表全集，36 张。
const EXPECTED_TABLES: &[&str] = &[
    // A. 实例和人格（5）
    "app_meta",
    "v_people",
    "persona_assets",
    "persona_releases",
    "persona_release_items",
    // B. 知识（6）
    "knowledge_items",
    "knowledge_chunks",
    "knowledge_sources",
    "knowledge_snapshots",
    "knowledge_indexes",
    "verification_layer_records",
    // C. 记忆（4）
    "memory_items",
    "memory_events",
    "memory_snapshots",
    "memory_sources",
    // D. 任务与表达（7）
    "tasks",
    "task_steps",
    "task_contexts",
    "conversations",
    "messages",
    "artifacts",
    "provenance",
    // E. 治理和反馈（5）
    "feedback_events",
    "change_proposals",
    "evaluations",
    "releases",
    "audit_events",
    // F. 能力和配置（9）
    "provider_configs",
    "model_profiles",
    "skills",
    "skill_versions",
    "capability_configs",
    "tools",
    "tool_versions",
    "user_tools",
    "executor_approvals",
];

fn 临时数据库() -> (tempfile::TempDir, rusqlite::Connection) {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let conn = open_database(&dir.path().join("vpeople.sqlite")).expect("打开数据库");
    (dir, conn)
}

#[test]
fn 迁移后恰好有三十六张用户表() {
    let (_dir, conn) = 临时数据库();
    apply_migrations(&conn).expect("执行迁移");

    let tables = user_tables(&conn);
    assert_eq!(
        tables.len(),
        EXPECTED_TABLES.len(),
        "用户表数量应为 {}，实际 {tables:?}",
        EXPECTED_TABLES.len()
    );
}

#[test]
fn 表名与裁定清单逐名一致() {
    let (_dir, conn) = 临时数据库();
    apply_migrations(&conn).expect("执行迁移");

    let actual = user_tables(&conn);
    let expected: BTreeSet<String> = EXPECTED_TABLES.iter().map(|s| s.to_string()).collect();

    let missing: Vec<&String> = expected.difference(&actual).collect();
    let extra: Vec<&String> = actual.difference(&expected).collect();

    assert!(missing.is_empty(), "缺少表：{missing:?}");
    assert!(extra.is_empty(), "多出表：{extra:?}");
}

#[test]
fn 外键约束处于启用状态() {
    let (_dir, conn) = 临时数据库();
    apply_migrations(&conn).expect("执行迁移");

    let enabled: i64 = conn
        .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
        .expect("读取外键开关");
    assert_eq!(enabled, 1, "SQLite 外键约束必须处于启用状态");
}

#[test]
fn 数据库处于预写日志模式() {
    let (_dir, conn) = 临时数据库();
    apply_migrations(&conn).expect("执行迁移");

    let mode: String = conn
        .query_row("PRAGMA journal_mode", [], |row| row.get(0))
        .expect("读取日志模式");
    assert_eq!(
        mode.to_lowercase(),
        "wal",
        "单机应用必须使用 WAL 模式改善读写并发"
    );
}

#[test]
fn 重复执行迁移是幂等的() {
    let (_dir, conn) = 临时数据库();

    let first = apply_migrations(&conn).expect("首次迁移");
    let second = apply_migrations(&conn).expect("重复迁移不应出错");

    assert_eq!(
        first.len(),
        migrations().len(),
        "首次迁移应把内置的迁移全部应用"
    );
    assert!(
        second.is_empty(),
        "重复迁移不应再应用任何版本，实际应用了 {second:?}"
    );
    assert_eq!(
        user_tables(&conn).len(),
        EXPECTED_TABLES.len(),
        "重复迁移不得产生额外表"
    );
}

#[test]
fn schema版本被记录在应用元数据中() {
    let (_dir, conn) = 临时数据库();
    apply_migrations(&conn).expect("执行迁移");

    let version: String = conn
        .query_row(
            "SELECT value FROM app_meta WHERE key = 'schema_version'",
            [],
            |row| row.get(0),
        )
        .expect("app_meta 中应记录 schema 版本");
    assert_eq!(
        version,
        migrations().last().expect("有内置迁移").version.to_string(),
        "版本要停在最后一个迁移上"
    );
}

#[test]
fn 任务状态列受枚举约束() {
    let (_dir, conn) = 临时数据库();
    apply_migrations(&conn).expect("执行迁移");

    conn.execute(
        "INSERT INTO v_people (person_id, display_name, positioning, instance_id, created_at, updated_at)
         VALUES ('p1', 'Growdu', '技术型数字人', 'inst-1', '2026-11-27T00:00:00Z', '2026-11-27T00:00:00Z')",
        [],
    )
    .expect("插入数字人");

    let result = conn.execute(
        "INSERT INTO tasks (task_id, person_id, task_type, status, created_at)
         VALUES ('t1', 'p1', 'chat', '不存在的状态', '2026-11-27T00:00:00Z')",
        [],
    );
    assert!(
        result.is_err(),
        "任务状态必须受 CHECK 约束，非法值不得入库"
    );
}

#[test]
fn 人格发布版本必须属于某个数字人() {
    let (_dir, conn) = 临时数据库();
    apply_migrations(&conn).expect("执行迁移");

    let result = conn.execute(
        "INSERT INTO persona_releases (release_id, person_id, status, created_at)
         VALUES ('rel-orphan', '不存在的数字人', 'draft', '2026-11-27T00:00:00Z')",
        [],
    );
    assert!(
        result.is_err(),
        "外键约束必须阻止悬挂的发布版本"
    );
}

#[test]
fn 发布版本引用不存在的数字人时被拒绝() {
    let (_dir, conn) = 临时数据库();
    apply_migrations(&conn).expect("执行迁移");

    conn.execute(
        "INSERT INTO v_people (person_id, display_name, positioning, instance_id, created_at, updated_at)
         VALUES ('p1', 'Growdu', '技术型数字人', 'inst-1', '2026-11-27T00:00:00Z', '2026-11-27T00:00:00Z')",
        [],
    )
    .expect("插入数字人");

    let result = conn.execute(
        "INSERT INTO persona_releases (release_id, person_id, status, created_at)
         VALUES ('rel-1', 'p1', 'draft', '2026-11-27T00:00:00Z')",
        [],
    );
    assert!(result.is_ok(), "存在的数字人应可创建发布版本");

    let dangling = conn.execute(
        "INSERT INTO persona_release_items (release_id, asset_kind, asset_id, asset_version, checksum)
         VALUES ('rel-1', 'identity', '不存在的资产', 1, 'deadbeef')",
        [],
    );
    assert!(
        dangling.is_err(),
        "发布项引用的资产必须真实存在"
    );
}
