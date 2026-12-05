//! 工具与工具版本仓储的 SQLite 实现。
//!
//! 工具表描述「这个工具是什么、要什么权限、能不能用」，
//! 版本表描述「某次执行用的是哪一版」。
//!
//! 与技能同一套路：版本号大小按点分数字比较（`1.10.0` 比 `1.2.0` 新），
//! 这套规则在领域层，实现直接复用，不在存储层另立一套。

use std::cmp::Ordering;

use rusqlite::Connection;
use vp_domain::ports::{RepositoryError, ToolRepository};
use vp_domain::skill::tool::{Tool, ToolVersion};

use super::{format_time, parse_time, storage_err};

/// 基于 SQLite 的工具仓储。
pub struct SqliteToolRepository<'a> {
    conn: &'a Connection,
}

impl<'a> SqliteToolRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }
}

impl ToolRepository for SqliteToolRepository<'_> {
    fn save_tool(&self, tool: &Tool) -> Result<(), RepositoryError> {
        self.conn
            .execute(
                "INSERT INTO tools
                    (tool_id, display_name, description, permissions, enabled,
                     quota_limit, quota_window_seconds,
                     created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT(tool_id) DO UPDATE SET
                    display_name = excluded.display_name,
                    description  = excluded.description,
                    permissions  = excluded.permissions,
                    enabled      = excluded.enabled,
                    quota_limit  = excluded.quota_limit,
                    quota_window_seconds = excluded.quota_window_seconds,
                    updated_at   = excluded.updated_at",
                rusqlite::params![
                    tool.tool_id,
                    tool.display_name,
                    tool.description,
                    tool.permissions,
                    i64::from(tool.enabled),
                    tool.quota_limit,
                    tool.quota_window_seconds,
                    format_time(tool.created_at),
                    format_time(tool.updated_at),
                ],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn load_tool(&self, tool_id: &str) -> Result<Option<Tool>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT tool_id, display_name, description, permissions, enabled,
                        quota_limit, quota_window_seconds,
                        created_at, updated_at
                 FROM tools WHERE tool_id = ?1",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([tool_id]).map_err(storage_err)?;
        let Some(row) = rows.next().map_err(storage_err)? else {
            return Ok(None);
        };

        Ok(Some(read_tool(row)?))
    }

    fn list_tools(&self, enabled_only: bool) -> Result<Vec<Tool>, RepositoryError> {
        // 筛选条件可选，用两套 SQL 而不在 SQL 里拼条件：
        // 参数化查询要求占位符个数固定。
        let sql = if enabled_only {
            "SELECT tool_id, display_name, description, permissions, enabled,
                    quota_limit, quota_window_seconds,
                    created_at, updated_at
             FROM tools WHERE enabled = 1
             ORDER BY created_at DESC, tool_id"
        } else {
            "SELECT tool_id, display_name, description, permissions, enabled,
                    quota_limit, quota_window_seconds,
                    created_at, updated_at
             FROM tools
             ORDER BY created_at DESC, tool_id"
        };

        let mut stmt = self.conn.prepare(sql).map_err(storage_err)?;
        let mut rows = stmt.query([]).map_err(storage_err)?;

        let mut 结果 = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            结果.push(read_tool(row)?);
        }
        Ok(结果)
    }

    fn save_version(&self, version: &ToolVersion) -> Result<(), RepositoryError> {
        self.conn
            .execute(
                "INSERT INTO tool_versions
                    (tool_version_id, tool_id, version, created_at)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(tool_version_id) DO UPDATE SET
                    version = excluded.version",
                rusqlite::params![
                    version.tool_version_id,
                    version.tool_id,
                    version.version,
                    format_time(version.created_at),
                ],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn load_version(&self, tool_version_id: &str) -> Result<Option<ToolVersion>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT tool_version_id, tool_id, version, created_at
                 FROM tool_versions WHERE tool_version_id = ?1",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([tool_version_id]).map_err(storage_err)?;
        let Some(row) = rows.next().map_err(storage_err)? else {
            return Ok(None);
        };

        Ok(Some(read_version(row)?))
    }

    fn list_versions(&self, tool_id: &str) -> Result<Vec<ToolVersion>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT tool_version_id, tool_id, version, created_at
                 FROM tool_versions WHERE tool_id = ?1",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([tool_id]).map_err(storage_err)?;
        let mut 结果 = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            结果.push(read_version(row)?);
        }

        // 版本号大小不是字符串大小，SQL 排不了，交给领域层那套规则排。
        结果.sort_by(比较版本从新到旧);
        Ok(结果)
    }

    fn latest_version(&self, tool_id: &str) -> Result<Option<ToolVersion>, RepositoryError> {
        Ok(self.list_versions(tool_id)?.into_iter().next())
    }

    fn delete_tool(&self, tool_id: &str) -> Result<(), RepositoryError> {
        self.conn
            .execute("DELETE FROM tools WHERE tool_id = ?1", [tool_id])
            .map_err(storage_err)?;
        Ok(())
    }
}

/// 从一行结果读出工具。
fn read_tool(row: &rusqlite::Row<'_>) -> Result<Tool, RepositoryError> {
    let enabled: i64 = row.get(4).map_err(storage_err)?;
    let quota_limit: Option<i64> = row.get(5).map_err(storage_err)?;
    let quota_window_seconds: Option<i64> = row.get(6).map_err(storage_err)?;
    let created_at: String = row.get(7).map_err(storage_err)?;
    let updated_at: String = row.get(8).map_err(storage_err)?;

    Ok(Tool {
        tool_id: row.get(0).map_err(storage_err)?,
        display_name: row.get(1).map_err(storage_err)?,
        description: row.get(2).map_err(storage_err)?,
        permissions: row.get(3).map_err(storage_err)?,
        enabled: enabled != 0,
        quota_limit,
        quota_window_seconds,
        created_at: parse_time(&created_at)?,
        updated_at: parse_time(&updated_at)?,
    })
}

/// 从一行结果读出工具版本。
fn read_version(row: &rusqlite::Row<'_>) -> Result<ToolVersion, RepositoryError> {
    let created_at: String = row.get(3).map_err(storage_err)?;

    Ok(ToolVersion {
        tool_version_id: row.get(0).map_err(storage_err)?,
        tool_id: row.get(1).map_err(storage_err)?,
        version: row.get(2).map_err(storage_err)?,
        created_at: parse_time(&created_at)?,
    })
}

/// 版本从新到旧的比较：左边更新时返回 `Less`。
fn 比较版本从新到旧(left: &ToolVersion, right: &ToolVersion) -> Ordering {
    if left.is_newer_than(right) {
        Ordering::Less
    } else if right.is_newer_than(left) {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}
