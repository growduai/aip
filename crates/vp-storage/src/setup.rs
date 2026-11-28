//! 首次启动向导的存储层状态。
//!
//! 依据 `docs/design-alignment-v1.0.md` G-08：
//! 「多实例并存时的资源占用与首次启动向导——首版可简化」。
//!
//! 这里的职责只有三件：
//!
//! 1. **该不该走向导**：只有真正空白的实例才需要引导。
//! 2. **标记向导已完成**：走完一次就不再打扰。
//! 3. **改显示名**：向导第一步要给数字人起名，名字要落到数据里。

use std::path::Path;

use rusqlite::Connection;

use crate::bootstrap::database_path;
use crate::error::StorageError;
use crate::sqlite::{current_schema_version, open_database};

/// 向导状态的元数据键。
const 完成标记: &str = "setup_completed";

/// 显示名的元数据键。
const 显示名键: &str = "display_name";

/// 数字人标识的元数据键。
const 数字人键: &str = "person_id";

/// 首次启动向导的状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetupStatus {
    /// 是否已经不需要走向导了。
    ///
    /// 三种情况都算「不需要」：向导走过并标记了、实例里已经有内容
    /// （说明它是向导出现之前就在用的旧实例）、或者本来就不是新实例。
    pub setup_completed: bool,
    /// 数字人当前显示名。
    pub display_name: String,
    /// 数字人标识。
    pub person_id: String,
    /// 实例根目录。
    pub root: String,
    /// 当前数据库 schema 版本。
    pub schema_version: i64,
}

/// 读向导状态。
///
/// 纯读：不写库。旧实例的判定靠「有没有内容」，不靠改标记。
pub fn setup_status(root: &Path) -> Result<SetupStatus, StorageError> {
    let conn = open_database(&database_path(root))?;
    let schema_version = current_schema_version(&conn)?;

    let display_name = read_meta(&conn, 显示名键)?.unwrap_or_else(|| "v-people".to_string());
    let person_id = read_meta(&conn, 数字人键)?.unwrap_or_default();

    let setup_completed = match read_meta(&conn, 完成标记)? {
        Some(_) => true,
        None => 实例有内容(&conn)?,
    };

    Ok(SetupStatus {
        setup_completed,
        display_name,
        person_id,
        root: root.to_string_lossy().to_string(),
        schema_version,
    })
}

/// 标记向导已完成。
///
/// 之后这个实例不再弹向导。
pub fn complete_setup(root: &Path) -> Result<(), StorageError> {
    let conn = open_database(&database_path(root))?;
    write_meta(&conn, 完成标记, "1")
}

/// 改数字人显示名。
///
/// 两处都要改：`app_meta` 是启动时的真值来源（`ensure_instance`
/// 每次启动都拿它同步人数表），人数表是界面上实时读的地方。
/// 只改一处，下次启动就会被覆盖回去。
pub fn rename_person(root: &Path, display_name: &str) -> Result<(), StorageError> {
    let 名字 = display_name.trim();
    if 名字.is_empty() {
        return Err(StorageError::InvalidData("数字人必须有显示名".into()));
    }

    let conn = open_database(&database_path(root))?;
    write_meta(&conn, 显示名键, 名字)?;

    let person_id = read_meta(&conn, 数字人键)?.unwrap_or_default();
    if !person_id.is_empty() {
        conn.execute(
            "UPDATE v_people SET display_name = ?1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
             WHERE person_id = ?2",
            rusqlite::params![名字, person_id],
        )?;
    }

    Ok(())
}

/// 判断实例是不是已经被人用过。
///
/// 用过的实例不该再弹首次启动向导：它多半是向导这个特性出现之前
/// 就在用的旧实例，再弹一次「欢迎使用」只是骚扰。
fn 实例有内容(conn: &Connection) -> Result<bool, StorageError> {
    const 表清单: &[&str] = &[
        "conversations",
        "knowledge_items",
        "persona_releases",
        "memory_items",
        "artifacts",
        "feedback_events",
    ];

    for 表 in 表清单 {
        let 数量: i64 = conn.query_row(&format!("SELECT COUNT(*) FROM {表}"), [], |row| {
            row.get(0)
        })?;
        if 数量 > 0 {
            return Ok(true);
        }
    }
    Ok(false)
}

/// 读一条元数据。
fn read_meta(conn: &Connection, key: &str) -> Result<Option<String>, StorageError> {
    let value = conn
        .query_row("SELECT value FROM app_meta WHERE key = ?1", [key], |row| {
            row.get::<_, String>(0)
        })
        .ok();
    Ok(value)
}

/// 写一条元数据。
fn write_meta(conn: &Connection, key: &str, value: &str) -> Result<(), StorageError> {
    conn.execute(
        "INSERT INTO app_meta (key, value, updated_at)
         VALUES (?1, ?2, strftime('%Y-%m-%dT%H:%M:%fZ','now'))
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        rusqlite::params![key, value],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sqlite::{apply_migrations, open_database};

    /// 一个只有表、没有数据的库。
    fn 空库() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().expect("创建临时目录");
        let conn = open_database(&dir.path().join("vpeople.sqlite")).expect("打开数据库");
        apply_migrations(&conn).expect("执行迁移");
        (dir, conn)
    }

    #[test]
    fn 元数据能写能读() {
        let (_dir, conn) = 空库();

        write_meta(&conn, "k", "v").expect("写元数据");
        assert_eq!(
            read_meta(&conn, "k").expect("读元数据").as_deref(),
            Some("v"),
            "写进去要读得出来"
        );
    }

    #[test]
    fn 没写过的元数据读出来是空() {
        let (_dir, conn) = 空库();

        assert_eq!(read_meta(&conn, "没写过的键").expect("读元数据"), None);
    }

    #[test]
    fn 空实例算没有内容() {
        let (_dir, conn) = 空库();

        assert!(
            !实例有内容(&conn).expect("应当能判断"),
            "刚建好的实例是空白的"
        );
    }

    #[test]
    fn 有产物的实例算有内容() {
        let (_dir, conn) = 空库();
        conn.execute(
            "INSERT INTO v_people (person_id, display_name, positioning, instance_id, created_at, updated_at)
             VALUES ('p1', 'Growdu', '', 'i1', '2026-11-28T00:00:00Z', '2026-11-28T00:00:00Z')",
            [],
        )
        .expect("插入数字人");
        conn.execute(
            "INSERT INTO artifacts (artifact_id, person_id, modality, path, created_at, updated_at)
             VALUES ('a1', 'p1', 'text', '/tmp/a1.txt', '2026-11-28T00:00:00Z', '2026-11-28T00:00:00Z')",
            [],
        )
        .expect("插入产物");

        assert!(
            实例有内容(&conn).expect("应当能判断"),
            "有产物就说明实例被人用过了"
        );
    }
}
