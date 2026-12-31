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
    backup::recover(root)?;
    let db = crate::core::workspace::db_path(root);
    if !db.exists() {
        return Err(AipError::WorkspaceMissing(root.display().to_string()));
    }
    let pool = sqlite::connect(&db, false).await?;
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
