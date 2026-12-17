//! 用例编排层（detailed-design §2.1）：流程与顺序在这里，不在内核。

pub mod approval;
pub mod chat;
pub mod conversation;
pub mod document;
pub mod exchange;
pub mod learning;
pub mod media;
pub mod model;
pub mod person;
pub mod presentation;
pub mod task;
pub mod timeline_ops;
pub mod workspace;

use std::path::Path;

use sqlx::SqlitePool;

use crate::adapters::sqlite;
use crate::error::{Result, VpeopleError};

/// 打开既有工作区的数据库；不存在时报 E_WORKSPACE_MISSING。
pub async fn open_workspace(root: &Path) -> Result<SqlitePool> {
    let db = crate::core::workspace::db_path(root);
    if !db.exists() {
        return Err(VpeopleError::WorkspaceMissing(root.display().to_string()));
    }
    sqlite::connect(&db, false).await
}
