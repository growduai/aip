//! workspace init / status 用例（detailed-design §4.2/§4.5/§14.1）。
//! 已有数据时拒绝静默覆盖；配置文件只在缺失时写入。

use std::path::Path;

use serde::Serialize;
use sqlx::SqlitePool;

use crate::adapters::sqlite;
use crate::config::{ModelsConfig, WorkspaceConfig};
use crate::core::workspace;
use crate::error::{Result, VpeopleError};

#[derive(Debug, Serialize)]
pub struct InitOutcome {
    pub root: String,
    pub schema_version: u32,
    pub adopted: bool,
}

pub async fn init(root: &Path, adopt: bool) -> Result<InitOutcome> {
    let db = workspace::db_path(root);
    if db.exists() && !adopt {
        return Err(VpeopleError::WorkspaceExists(root.display().to_string()));
    }
    std::fs::create_dir_all(root)?;
    workspace::ensure_dirs(root)?;
    // 写锁在 init 全程持有（守卫 drop 即释放）
    let _guard = workspace::acquire_writer_lock(root)?;

    let existed = db.exists();
    let pool = sqlite::connect(&db, true).await?;
    sqlite::migrate(&pool).await?;
    let version = sqlite::schema_version(&pool).await?;
    crate::services::audit::record(
        &pool,
        None,
        None,
        "user",
        if existed {
            "workspace.adopted"
        } else {
            "workspace.initialized"
        },
        serde_json::json!({"root": root.display().to_string()}),
    )
    .await?;
    pool.close().await;

    write_config_if_absent(root, "config/workspace.json", &WorkspaceConfig::default())?;
    write_config_if_absent(root, "config/models.json", &ModelsConfig::empty())?;

    Ok(InitOutcome {
        root: root.display().to_string(),
        schema_version: version,
        adopted: existed,
    })
}

fn write_config_if_absent<T: serde::Serialize>(root: &Path, rel: &str, value: &T) -> Result<()> {
    let path = root.join(rel);
    if path.exists() {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let body = serde_json::to_string_pretty(value)?;
    std::fs::write(path, body + "\n")?;
    Ok(())
}

#[derive(Debug, Serialize)]
pub struct WorkspaceStatus {
    pub root: String,
    pub initialized: bool,
    pub schema_version: Option<u32>,
    pub people_count: Option<u64>,
    pub missing_dirs: Vec<String>,
}

pub async fn status(root: &Path) -> Result<WorkspaceStatus> {
    let db = workspace::db_path(root);
    let missing = workspace::missing_dirs(root);
    if !db.exists() {
        return Err(VpeopleError::WorkspaceMissing(root.display().to_string()));
    }
    let pool: SqlitePool = sqlite::connect(&db, false).await?;
    let version = sqlite::schema_version(&pool).await?;
    let people = sqlite::count(&pool, "people").await?;
    pool.close().await;
    Ok(WorkspaceStatus {
        root: root.display().to_string(),
        initialized: true,
        schema_version: Some(version),
        people_count: Some(people),
        missing_dirs: missing,
    })
}
