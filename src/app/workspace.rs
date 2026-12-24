//! workspace init / status 用例（detailed-design §4.2/§4.5/§14.1）。
//! 已有数据时拒绝静默覆盖；配置文件只在缺失时写入。

use std::path::Path;

use serde::Serialize;
use sqlx::SqlitePool;

use crate::adapters::sqlite;
use crate::config::{ModelsConfig, WorkspaceConfig};
use crate::core::workspace;
use crate::error::{AipError, Result};

#[derive(Debug, Serialize)]
pub struct InitOutcome {
    pub root: String,
    pub schema_version: u32,
    pub adopted: bool,
}

pub async fn init(root: &Path, adopt: bool) -> Result<InitOutcome> {
    let db = workspace::db_path(root);
    if db.exists() && !adopt {
        return Err(AipError::WorkspaceExists(root.display().to_string()));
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

#[derive(Debug, Serialize, Default)]
pub struct HealthReport {
    pub fts_rows: u64,
    pub chunks_rows: u64,
    pub fts_consistent: bool,
    pub objects_rows: u64,
    pub objects_files_sampled: usize,
    pub objects_missing: usize,
    pub dangling_commits: u64,
    pub audit_events: u64,
}

#[derive(Debug, Serialize)]
pub struct WorkspaceStatus {
    pub root: String,
    pub initialized: bool,
    pub schema_version: Option<u32>,
    pub people_count: Option<u64>,
    pub missing_dirs: Vec<String>,
    /// §4.5 一致性健康摘要
    pub health: Option<HealthReport>,
}

pub async fn status(root: &Path) -> Result<WorkspaceStatus> {
    let db = workspace::db_path(root);
    let missing = workspace::missing_dirs(root);
    if !db.exists() {
        return Err(AipError::WorkspaceMissing(root.display().to_string()));
    }
    let pool: SqlitePool = sqlite::connect(&db, false).await?;
    let version = sqlite::schema_version(&pool).await?;
    let people = sqlite::count(&pool, "people").await?;
    let health = health_report(&pool, root).await;
    pool.close().await;
    Ok(WorkspaceStatus {
        root: root.display().to_string(),
        initialized: true,
        schema_version: Some(version),
        people_count: Some(people),
        missing_dirs: missing,
        health: Some(health),
    })
}

/// §4.5 一致性健康报告：FTS↔chunks 行数一致、objects 行↔文件抽样校验、
/// 悬空提交数（branches 之外的提交引用）、审计事件量。全部只读。
async fn health_report(pool: &SqlitePool, root: &Path) -> crate::app::workspace::HealthReport {
    let fts: u64 = sqlx::query_as("SELECT COUNT(*) FROM knowledge_fts")
        .fetch_one(pool)
        .await
        .map(|(c,): (i64,)| c as u64)
        .unwrap_or(0);
    let chunks: u64 = sqlx::query_as("SELECT COUNT(*) FROM knowledge_chunks")
        .fetch_one(pool)
        .await
        .map(|(c,): (i64,)| c as u64)
        .unwrap_or(0);
    let objects_rows: u64 = sqlx::query_as("SELECT COUNT(*) FROM objects")
        .fetch_one(pool)
        .await
        .map(|(c,): (i64,)| c as u64)
        .unwrap_or(0);
    // 对象文件抽样：最多抽 20 个对象行核对磁盘文件存在
    let sample_rows: Vec<(String,)> = sqlx::query_as("SELECT object_hash FROM objects LIMIT 20")
        .fetch_all(pool)
        .await
        .unwrap_or_default();
    let mut objects_missing = 0usize;
    for (h,) in &sample_rows {
        if !root.join("objects").join(&h[..2]).join(h).exists() {
            objects_missing += 1;
        }
    }
    // 悬空提交：不在任何分支头祖先链且无子提交引用的提交（简化：非任何分支头的叶子提交）
    let dangling: u64 = sqlx::query_as(
        "SELECT COUNT(*) FROM commits c WHERE NOT EXISTS \
         (SELECT 1 FROM commit_parents cp WHERE cp.parent_id = c.commit_id) \
         AND NOT EXISTS (SELECT 1 FROM branches b WHERE b.head_commit_id = c.commit_id) \
         AND NOT EXISTS (SELECT 1 FROM tags t WHERE t.commit_id = c.commit_id)",
    )
    .fetch_one(pool)
    .await
    .map(|(c,): (i64,)| c as u64)
    .unwrap_or(0);
    let audit_events = crate::services::audit::count(pool).await.unwrap_or(0);
    crate::app::workspace::HealthReport {
        fts_rows: fts,
        chunks_rows: chunks,
        fts_consistent: fts == chunks,
        objects_rows,
        objects_files_sampled: sample_rows.len(),
        objects_missing,
        dangling_commits: dangling,
        audit_events,
    }
}

/// FTS 重建（§4.5 一致性修复）：以 knowledge_chunks 为准全量重灌 knowledge_fts。
/// 适用于：归档/清理文档后 FTS 残留行（trigram FTS 无法被无 tokenizer 的
/// 工具按行删）、备份恢复后的索引重建（testing.md §4.7「FTS 索引可重建」）。
/// 返回 (重建前行数, 重灌行数)。
pub async fn rebuild_fts(pool: &SqlitePool) -> Result<(u64, u64)> {
    let (old,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM knowledge_fts")
        .fetch_one(pool)
        .await
        .map(|(c,): (i64,)| (c,))
        .unwrap_or((0,));
    sqlx::query("DELETE FROM knowledge_fts")
        .execute(pool)
        .await?;
    let rows: Vec<(String, String, String, i64, String)> = sqlx::query_as(
        "SELECT text, person_id, source_id, source_revision, chunk_id FROM knowledge_chunks",
    )
    .fetch_all(pool)
    .await?;
    let mut inserted = 0u64;
    for (text, person_id, source_id, revision, chunk_id) in &rows {
        sqlx::query(
            "INSERT INTO knowledge_fts (text, person_id, source_id, source_revision, chunk_id) \
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(text)
        .bind(person_id)
        .bind(source_id)
        .bind(revision)
        .bind(chunk_id)
        .execute(pool)
        .await?;
        inserted += 1;
    }
    crate::services::audit::record(
        pool,
        None,
        None,
        "user",
        "workspace.rebuild_fts",
        serde_json::json!({"before": old, "inserted": inserted}),
    )
    .await?;
    Ok((old as u64, inserted))
}
