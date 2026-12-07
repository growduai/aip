//! 用户自定义工具仓储的 SQLite 实现。
//!
//! 这一张表存「怎么调」：方法、地址、时限与密钥**引用**。
//! 工具本身（名字、说明、权限、配额）在 `tools` 表里——
//! 权限闸与配额闸查的是注册表（`docs/kernel.md` §2.9.1）。

use rusqlite::Connection;
use vp_domain::ports::{RepositoryError, UserToolRepository};
use vp_domain::skill::user_tool::UserTool;

use super::{format_time, parse_time, storage_err};

/// 基于 SQLite 的用户工具仓储。
pub struct SqliteUserToolRepository<'a> {
    conn: &'a Connection,
}

impl<'a> SqliteUserToolRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }
}

impl UserToolRepository for SqliteUserToolRepository<'_> {
    fn save_user_tool(&self, tool: &UserTool) -> Result<(), RepositoryError> {
        self.conn
            .execute(
                "INSERT INTO user_tools
                    (tool_id, display_name, description, method, url,
                     timeout_seconds, secret_ref, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT(tool_id) DO UPDATE SET
                    display_name = excluded.display_name,
                    description  = excluded.description,
                    method       = excluded.method,
                    url          = excluded.url,
                    timeout_seconds = excluded.timeout_seconds,
                    secret_ref   = excluded.secret_ref,
                    updated_at   = excluded.updated_at",
                rusqlite::params![
                    tool.tool_id,
                    tool.display_name,
                    tool.description,
                    tool.method,
                    tool.url,
                    tool.timeout_seconds,
                    tool.secret_ref,
                    format_time(tool.created_at),
                    format_time(tool.updated_at),
                ],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn load_user_tool(&self, tool_id: &str) -> Result<Option<UserTool>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT tool_id, display_name, description, method, url,
                        timeout_seconds, secret_ref, created_at, updated_at
                 FROM user_tools WHERE tool_id = ?1",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([tool_id]).map_err(storage_err)?;
        let Some(row) = rows.next().map_err(storage_err)? else {
            return Ok(None);
        };
        Ok(Some(read_user_tool(row)?))
    }

    fn list_user_tools(&self) -> Result<Vec<UserTool>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT tool_id, display_name, description, method, url,
                        timeout_seconds, secret_ref, created_at, updated_at
                 FROM user_tools
                 ORDER BY created_at DESC, tool_id",
            )
            .map_err(storage_err)?;
        let mut rows = stmt.query([]).map_err(storage_err)?;

        let mut 结果 = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            结果.push(read_user_tool(row)?);
        }
        Ok(结果)
    }

    fn delete_user_tool(&self, tool_id: &str) -> Result<(), RepositoryError> {
        self.conn
            .execute("DELETE FROM user_tools WHERE tool_id = ?1", [tool_id])
            .map_err(storage_err)?;
        Ok(())
    }
}

/// 从一行结果读出用户工具。
fn read_user_tool(row: &rusqlite::Row<'_>) -> Result<UserTool, RepositoryError> {
    let created_at: String = row.get(7).map_err(storage_err)?;
    let updated_at: String = row.get(8).map_err(storage_err)?;

    Ok(UserTool {
        tool_id: row.get(0).map_err(storage_err)?,
        display_name: row.get(1).map_err(storage_err)?,
        description: row.get(2).map_err(storage_err)?,
        method: row.get(3).map_err(storage_err)?,
        url: row.get(4).map_err(storage_err)?,
        timeout_seconds: row.get(5).map_err(storage_err)?,
        secret_ref: row.get(6).map_err(storage_err)?,
        created_at: parse_time(&created_at)?,
        updated_at: parse_time(&updated_at)?,
    })
}
