//! 用例编排层（detailed-design §2.1）：流程与顺序在这里，不在内核。

pub mod accounts;
pub use forms::adapt;
pub mod approval;
pub mod asset;
pub mod backup;
pub mod bundle;
pub mod capability;
mod capability_deps;
pub mod capability_kit;
pub mod catalog;
pub mod chat;
pub mod code;
pub mod compose;
pub mod conversation;
pub mod doctor;
pub mod document;
pub mod exchange;
pub(crate) mod extension_tasks;
pub mod handoff;
pub mod identity;
mod intent;
pub mod learning;
pub mod legacy;

pub mod media;
pub mod model;
pub mod narrated;
pub mod speech;
pub use builtins::narration;
pub mod operations;
pub mod person;
pub mod persona;
pub mod pipeline;
pub mod preflight;
pub mod presentation;
pub mod production;
pub use builtins::recording;
pub use forms::publish;
pub mod external_calls;
pub mod script_review;
pub mod sequence;
pub mod stage_context;
pub mod task;
pub mod timeline_ops;
pub mod work_thread;
pub mod work_view;
pub mod workspace;

use std::path::Path;

use sqlx::SqlitePool;

use crate::adapters::sqlite;
use crate::error::{AipError, Result};

/// 打开既有工作区的数据库；不存在时报 E_WORKSPACE_MISSING。
/// 打开时应用未跑的迁移（§4.3：迁移可升级本地工作区；迁移只追加，安全）。
pub async fn open_workspace(root: &Path) -> Result<SqlitePool> {
    open_inner(root, false).await
}

/// 桌面启动入口。调用方持有工作区写锁，备份失败时不得开始迁移。
pub async fn open_workspace_with_backup(root: &Path) -> Result<SqlitePool> {
    open_inner(root, true).await
}

async fn open_inner(root: &Path, protect_upgrade: bool) -> Result<SqlitePool> {
    backup::recover(root)?;
    let db = crate::core::workspace::db_path(root);
    if !db.exists() {
        return Err(AipError::WorkspaceMissing(root.display().to_string()));
    }
    let pool = sqlite::connect(&db, false).await?;
    if protect_upgrade && sqlite::pending_upgrade(&pool).await? {
        let out = root.join("upgrade-backups");
        if out.is_symlink() {
            return Err(AipError::Usage("升级备份目录不能是符号链接".into()));
        }
        backup::backup(root, &out, &pool).await.map_err(|err| {
            AipError::Conflict(format!(
                "升级前备份失败，未开始迁移。请检查空间和目录权限。{err}"
            ))
        })?;
    }
    sqlite::migrate(&pool).await?;
    unit::recover(root, &pool).await?;
    Ok(pool)
}

pub use builtins::studio;

pub mod providers;

pub mod workshop;

pub mod file_task;

mod builtins;

mod forms;

pub mod upgrade;

mod runner;

pub mod flow;

pub mod goal;

pub(crate) mod timeline_store;

mod workflow;
fn workflow_hooks() -> &'static dyn workflow::WorkflowHook {
    &builtins::workflows::ManifestHooks
}

mod builder;

#[doc(hidden)]
pub mod runtime_lock;

mod unit;

pub mod citations;
mod cognition;
pub mod sources;
