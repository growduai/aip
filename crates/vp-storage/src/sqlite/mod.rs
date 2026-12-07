//! SQLite 连接与迁移。
//!
//! 数据库原则见 `docs/v-people-single-machine-architecture-v1.2.md` §6.1：
//! 启用外键约束、WAL 模式、schema migration 管理升级。

pub mod migrate;

use std::path::Path;

use rusqlite::Connection;

pub use migrate::{
    apply_migration_list, apply_migrations, current_schema_version, migrations, Migration,
};

use crate::error::StorageError;

/// 打开数据库并应用数据库原则中的基础设置。
///
/// 已存在的数据库文件会被复用；不存在的会被创建。
pub fn open_database(path: &Path) -> Result<Connection, StorageError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }

    let conn = Connection::open(path)?;

    // 外键约束默认关闭，必须显式开启。
    conn.pragma_update(None, "foreign_keys", true)?;
    // WAL 模式改善本机读写并发。
    conn.pragma_update(None, "journal_mode", "WAL")?;
    // 等待锁而不是立刻失败，避免多进程竞争时误报错误。
    conn.busy_timeout(std::time::Duration::from_secs(5))?;

    Ok(conn)
}

/// 列出数据库中的用户表名（不含 SQLite 内部表、FTS 影子表与 FTS 虚拟表）。
///
/// 全文索引用的是 FTS5 虚拟表，它在 `sqlite_master` 里也是 `type = 'table'，
/// 但不是业务表——`docs/kernel.md` §6.1 的「33 张核心表」指的是业务表，
/// 索引表另计在 `knowledge_indexes` 里。这里按建表语句把它排除。
pub fn user_tables(conn: &Connection) -> std::collections::BTreeSet<String> {
    let mut stmt = match conn.prepare(
        "SELECT name FROM sqlite_master
         WHERE type = 'table'
           AND name NOT LIKE 'sqlite_%'
           AND name NOT LIKE '%_data'
           AND name NOT LIKE '%_idx'
           AND name NOT LIKE '%_content'
           AND name NOT LIKE '%_docsize'
           AND name NOT LIKE '%_config'
           AND sql NOT LIKE 'CREATE VIRTUAL TABLE%'
         ORDER BY name",
    ) {
        Ok(stmt) => stmt,
        Err(_) => return Default::default(),
    };

    let rows = stmt.query_map([], |row| row.get::<_, String>(0));
    match rows {
        Ok(iter) => iter.filter_map(|r| r.ok()).collect(),
        Err(_) => Default::default(),
    }
}
