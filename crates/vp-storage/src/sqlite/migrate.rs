//! schema 迁移执行器。
//!
//! 迁移版本记录在 `app_meta` 的 `schema_version` 键中，与应用版本独立管理
//! （`docs/v-people-single-machine-architecture-v1.2.md` §10.3）。

use rusqlite::Connection;

use crate::error::StorageError;

/// 一个迁移版本。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Migration {
    pub version: i64,
    pub name: &'static str,
    pub sql: &'static str,
}

/// 全部迁移，按版本升序。
pub fn migrations() -> &'static [Migration] {
    &[
        Migration {
            version: 1,
            name: "initial_schema",
            sql: include_str!("../../../../migrations/001_initial.sql"),
        },
        Migration {
            version: 2,
            name: "task_execution_options",
            sql: include_str!("../../../../migrations/002_task_execution_options.sql"),
        },
        Migration {
            version: 3,
            name: "knowledge_embeddings",
            sql: include_str!("../../../../migrations/003_knowledge_embeddings.sql"),
        },
        Migration {
            version: 4,
            name: "task_step_tool",
            sql: include_str!("../../../../migrations/004_task_step_tool.sql"),
        },
        Migration {
            version: 5,
            name: "tools",
            sql: include_str!("../../../../migrations/005_tools.sql"),
        },
        Migration {
            version: 6,
            name: "executor_approvals",
            sql: include_str!("../../../../migrations/006_executor_approvals.sql"),
        },
        Migration {
            version: 7,
            name: "provenance_identity_version",
            sql: include_str!("../../../../migrations/007_provenance_identity_version.sql"),
        },
        Migration {
            version: 8,
            name: "tool_quota",
            sql: include_str!("../../../../migrations/008_tool_quota.sql"),
        },
        Migration {
            version: 9,
            name: "user_tools",
            sql: include_str!("../../../../migrations/009_user_tools.sql"),
        },
        Migration {
            version: 10,
            name: "verification_layer_records",
            sql: include_str!("../../../../migrations/010_verification_layer_records.sql"),
        },
        Migration {
            version: 11,
            name: "artifact_lineage",
            sql: include_str!("../../../../migrations/011_artifact_lineage.sql"),
        },
        Migration {
            version: 12,
            name: "context_freeze",
            sql: include_str!("../../../../migrations/012_context_freeze.sql"),
        },
        Migration {
            version: 13,
            name: "rerun_attempt",
            sql: include_str!("../../../../migrations/013_rerun_attempt.sql"),
        },
        Migration {
            version: 14,
            name: "plan_dependencies",
            sql: include_str!("../../../../migrations/014_plan_dependencies.sql"),
        },
        Migration {
            version: 15,
            name: "plan_approval",
            sql: include_str!("../../../../migrations/015_plan_approval.sql"),
        },
    ]
}

/// 读取当前 schema 版本。未迁移过的数据库视为 0。
pub fn current_schema_version(conn: &Connection) -> Result<i64, StorageError> {
    let table_exists: Option<String> = conn
        .query_row(
            "SELECT name FROM sqlite_master WHERE type='table' AND name='app_meta'",
            [],
            |row| row.get(0),
        )
        .ok();
    if table_exists.is_none() {
        return Ok(0);
    }

    let value: Option<String> = conn
        .query_row(
            "SELECT value FROM app_meta WHERE key = 'schema_version'",
            [],
            |row| row.get(0),
        )
        .ok();
    Ok(value.and_then(|v| v.parse::<i64>().ok()).unwrap_or(0))
}

/// 执行所有尚未应用的迁移，返回本次实际应用的版本号。
///
/// 重复调用是幂等的：已应用的版本会被跳过。
pub fn apply_migrations(conn: &Connection) -> Result<Vec<i64>, StorageError> {
    apply_migration_list(conn, migrations())
}

/// 按给定的迁移清单执行迁移。
///
/// 拆出来是为了能测「迁移失败」这条路径：内置清单里的迁移都是好的，
/// 测不出失败时到底发生了什么（`docs/v-people-single-machine-architecture-v1.2.md`
/// §10.3 要求迁移失败时保留原数据库）。
pub fn apply_migration_list(
    conn: &Connection,
    清单: &[Migration],
) -> Result<Vec<i64>, StorageError> {
    let mut current = current_schema_version(conn)?;
    let mut applied = Vec::new();

    for migration in 清单 {
        if migration.version <= current {
            continue;
        }

        conn.execute_batch("BEGIN")
            .map_err(|source| StorageError::Migration {
                version: migration.version,
                source,
            })?;
        let outcome = conn.execute_batch(migration.sql).and_then(|_| {
            conn.execute(
                "INSERT INTO app_meta (key, value, updated_at)
                 VALUES ('schema_version', ?1, strftime('%Y-%m-%dT%H:%M:%fZ','now'))
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
                [migration.version.to_string()],
            )
        });

        match outcome {
            Ok(_) => {
                conn.execute_batch("COMMIT").map_err(|source| StorageError::Migration {
                    version: migration.version,
                    source,
                })?;
                current = migration.version;
                applied.push(migration.version);
            }
            Err(source) => {
                let _ = conn.execute_batch("ROLLBACK");
                return Err(StorageError::Migration {
                    version: migration.version,
                    source,
                });
            }
        }
    }

    Ok(applied)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 迁移列表按版本升序且非空() {
        let list = migrations();
        assert!(!list.is_empty());
        let versions: Vec<i64> = list.iter().map(|m| m.version).collect();
        let mut sorted = versions.clone();
        sorted.sort_unstable();
        assert_eq!(versions, sorted, "迁移必须按版本升序排列");
        assert_eq!(versions[0], 1, "首个迁移版本必须是 1");
    }

    #[test]
    fn 迁移版本号互不重复() {
        let list = migrations();
        let mut seen = std::collections::BTreeSet::new();
        for m in list {
            assert!(seen.insert(m.version), "迁移版本 {} 重复", m.version);
        }
    }

    #[test]
    fn 未迁移的数据库版本为零() {
        let conn = Connection::open_in_memory().unwrap();
        assert_eq!(current_schema_version(&conn).unwrap(), 0);
    }

    #[test]
    fn 内置迁移会被全部应用() {
        let conn = Connection::open_in_memory().unwrap();
        let applied = apply_migrations(&conn).unwrap();
        assert_eq!(
            applied.len(),
            migrations().len(),
            "内置的迁移要全部被应用"
        );
        assert_eq!(
            current_schema_version(&conn).unwrap(),
            migrations().last().unwrap().version,
            "版本要停在最后一个迁移上"
        );
    }

    #[test]
    fn 重复应用迁移是幂等的() {
        let conn = Connection::open_in_memory().unwrap();
        apply_migrations(&conn).unwrap();
        let 第二次 = apply_migrations(&conn).unwrap();
        assert!(第二次.is_empty(), "已应用的迁移不该再跑一遍");
    }

    #[test]
    fn 迁移失败时回滚到上一个版本() {
        let conn = Connection::open_in_memory().unwrap();
        let 清单 = [
            Migration {
                version: 1,
                name: "建表",
                sql: "CREATE TABLE app_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL, updated_at TEXT NOT NULL);
                      CREATE TABLE t (a INTEGER);",
            },
            Migration {
                version: 2,
                name: "坏迁移",
                sql: "这不是 SQL",
            },
        ];

        let 结果 = apply_migration_list(&conn, &清单);

        assert!(结果.is_err(), "坏迁移该报错");
        assert_eq!(
            current_schema_version(&conn).unwrap(),
            1,
            "失败要回滚，库要停在旧版本上"
        );
        let 表在: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE name = 't'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(表在, 1, "已经成功的迁移要留下");
    }

    #[test]
    fn 失败的迁移不留下半截表() {
        let conn = Connection::open_in_memory().unwrap();
        let 清单 = [
            Migration {
                version: 1,
                name: "建表",
                sql: "CREATE TABLE app_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL, updated_at TEXT NOT NULL);",
            },
            Migration {
                version: 2,
                name: "半截迁移",
                sql: "CREATE TABLE 好表 (a INTEGER); 这不是 SQL;",
            },
        ];

        let _ = apply_migration_list(&conn, &清单);

        let 表在: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE name = '好表'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(表在, 0, "失败的那次迁移不能留下半截表");
    }
}
