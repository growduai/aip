//! workspace backup / restore（detailed-design §4.6、configuration.md §8）：
//! SQLite 一致副本（VACUUM INTO）+ 文件树复制 + manifest 哈希清单；
//! 恢复先校验全部哈希 → 隔离预览 → 确认后原子换入。备份含 config（D17：
//! api_key 明文在其中）——用户须自行保护备份。

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::path::{Path, PathBuf};

use crate::error::{AipError, Result};
use crate::ids;

#[derive(Debug, Serialize, Deserialize)]
pub struct BackupManifest {
    pub format: String,
    pub format_version: u32,
    pub created_at: String,
    pub schema_version: u32,
    pub files: Vec<ManifestFile>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ManifestFile {
    pub path: String,
    pub size: u64,
    pub sha256: String,
}

/// 备份清单文件名与目录结构常量。
pub const MANIFEST_NAME: &str = "backup.json";
const BACKUP_DIRS: &[&str] = &["config", "people", "objects", "staging/tasks"];

/// 生成备份到 output_dir：aip.backup.sqlite + 文件树 + backup.json。
pub async fn backup(
    ws_root: &Path,
    output_dir: &Path,
    pool: &SqlitePool,
) -> Result<BackupManifest> {
    std::fs::create_dir_all(output_dir)?;
    let output = output_dir.canonicalize()?;
    for name in BACKUP_DIRS {
        let source = ws_root.join(name);
        if source.is_symlink()
            || (source.exists() && output.starts_with(source.canonicalize()?))
            || ws_root.join("staging").is_symlink()
        {
            return Err(AipError::Usage("备份源不能为符号链接或包含备份目标".into()));
        }
    }
    let staging = output_dir.join(format!("staging-{}", ids::new_id()));
    std::fs::create_dir_all(&staging)?;

    // 1. SQLite 一致副本（VACUUM INTO，含 WAL 已合并内容）
    let db_copy = staging.join("aip.backup.sqlite");
    sqlx::query("VACUUM INTO ?")
        .bind(db_copy.display().to_string())
        .execute(pool)
        .await?;

    // 2. 文件树复制（config/people/objects）
    let mut files: Vec<ManifestFile> = Vec::new();
    let mut copy_tree = |src_rel: &str| -> Result<()> {
        let src = ws_root.join(src_rel);
        if !src.exists() {
            return Ok(());
        }
        copy_recursive(&src, &staging.join(src_rel), src_rel, &mut files)?;
        Ok(())
    };
    for name in BACKUP_DIRS {
        copy_tree(name)?;
    }

    // 3. manifest（含 sqlite 本体）
    files.push(manifest_file(&staging, &staging, "aip.backup.sqlite")?);
    files.sort_by(|a, b| a.path.cmp(&b.path));
    // schema_version 记工作区配置 schema（1）；SQLite 迁移版本由
    // restore_prepare 的探针独立守卫（backup sqlite vs 当前程序迁移版本）
    let manifest = BackupManifest {
        format: "aip-backup".into(),
        format_version: 1,
        created_at: ids::now_iso(),
        schema_version: crate::config::SCHEMA_VERSION,
        files,
    };
    let manifest_path = staging.join(MANIFEST_NAME);
    std::fs::write(&manifest_path, serde_json::to_string_pretty(&manifest)?)?;

    // 4. staging 原子换名为正式备份目录（同盘 rename）
    let final_dir = output_dir.join(format!("backup-{}", ids::now_iso().replace([':', '-'], "")));
    std::fs::rename(&staging, &final_dir)?;
    let _ = sync_dir(output_dir);

    Ok(serde_json::from_slice(&std::fs::read(
        final_dir.join(MANIFEST_NAME),
    )?)?)
}

/// 恢复：校验 manifest 全部哈希 → 校验 schema 可迁移 → 返回 staging 预览路径。
/// 确认换入（swap-into）由调用方在用户确认后执行。
pub async fn restore_prepare(
    _pool: &SqlitePool,
    ws_root: &Path,
    backup_dir: &Path,
) -> Result<PathBuf> {
    let manifest_path = backup_dir.join(MANIFEST_NAME);
    let manifest: BackupManifest = serde_json::from_slice(&std::fs::read(&manifest_path)?)
        .map_err(|_| AipError::Usage(format!("备份清单无效：{}", manifest_path.display())))?;
    if manifest.format != "aip-backup" {
        return Err(AipError::Usage(format!(
            "不是 aip 备份（format={}）",
            manifest.format
        )));
    }
    if manifest.schema_version > 1 {
        return Err(AipError::Usage(format!(
            "备份 schema 版本 {} 高于当前程序支持（1）；请升级程序后重试",
            manifest.schema_version
        )));
    }
    let base = backup_dir.canonicalize()?;
    let mut seen = std::collections::HashSet::new();
    for f in &manifest.files {
        let path = Path::new(&f.path);
        if !seen.insert(path)
            || !super::capability::safe_relative(&f.path)
            || (f.path != "aip.backup.sqlite"
                && !BACKUP_DIRS
                    .iter()
                    .any(|d| path.starts_with(d) && path != Path::new(d)))
            || base
                .join(path)
                .canonicalize()
                .is_ok_and(|p| !p.starts_with(&base))
        {
            return Err(AipError::PolicyDenied("备份文件路径无效".into()));
        }
    }
    if !seen.contains(Path::new("aip.backup.sqlite")) || ws_root.join("staging").is_symlink() {
        return Err(AipError::PolicyDenied("缺少数据库或暂存路径无效".into()));
    }
    // 逐文件哈希校验（先于任何写入）
    for f in &manifest.files {
        let p = backup_dir.join(&f.path);
        let bytes = std::fs::read(&p)
            .map_err(|e| AipError::PolicyDenied(format!("备份缺少文件 {}：{e}", f.path)))?;
        let actual = ids::sha256_hex(&bytes);
        if actual != f.sha256 {
            return Err(AipError::PolicyDenied(format!(
                "备份文件哈希不符：{}（manifest {} / 实际 {actual}）",
                f.path,
                &f.sha256[..12.min(f.sha256.len())]
            )));
        }
    }
    // 隔离预览目录（校验后的完整副本）
    let preview = ws_root.join(format!("staging/restore-{}", ids::new_id()));
    std::fs::create_dir_all(preview.parent().unwrap())?;
    for f in &manifest.files {
        if f.path == MANIFEST_NAME {
            continue;
        }
        let src = backup_dir.join(&f.path);
        let dst = preview.join(&f.path);
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(&src, &dst)?;
        if ids::sha256_hex(&std::fs::read(&dst)?) != f.sha256 {
            return Err(AipError::PolicyDenied("复制期间备份内容变化".into()));
        }
    }
    // schema 兼容性：备份的 sqlite 版本不得高于当前程序迁移版本
    let backup_db = preview.join("aip.backup.sqlite");
    let probe = crate::adapters::sqlite::connect(&backup_db, false).await?;
    let backup_schema = crate::adapters::sqlite::schema_version(&probe).await?;
    probe.close().await;
    let current =
        crate::adapters::sqlite::connect(&crate::core::workspace::db_path(ws_root), false).await?;
    let current_schema = crate::adapters::sqlite::schema_version(&current).await?;
    current.close().await;
    if backup_schema > current_schema {
        return Err(AipError::Usage(format!(
            "备份 schema 版本 {backup_schema} 高于当前程序支持（{current_schema}）；请升级程序后重试"
        )));
    }

    Ok(preview)
}

fn copy_recursive(
    src: &Path,
    dst: &Path,
    rel_prefix: &str,
    files: &mut Vec<ManifestFile>,
) -> Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ft = entry.file_type()?;
        if !ft.is_file() && !ft.is_dir() {
            return Err(AipError::Usage("备份目录含链接或特殊文件".into()));
        }
        let rel = format!(
            "{}/{}",
            rel_prefix.trim_end_matches('/'),
            entry.file_name().to_string_lossy()
        );
        if ft.is_dir() {
            copy_recursive(&entry.path(), &dst.join(entry.file_name()), &rel, files)?;
        } else {
            let bytes = std::fs::read(entry.path())?;
            std::fs::write(dst.join(entry.file_name()), &bytes)?;
            files.push(ManifestFile {
                path: rel,
                size: bytes.len() as u64,
                sha256: ids::sha256_hex(&bytes),
            });
        }
    }
    Ok(())
}

fn manifest_file(_staging: &Path, root: &Path, rel: &str) -> Result<ManifestFile> {
    let path = root.join(rel);
    let bytes = std::fs::read(&path)?;
    Ok(ManifestFile {
        path: rel.to_string(),
        size: bytes.len() as u64,
        sha256: ids::sha256_hex(&bytes),
    })
}

fn sync_dir(dir: &Path) -> std::io::Result<()> {
    std::fs::File::open(dir)?.sync_all()
}

/// 确认后的原子换入：当前工作区数据先移入 pre-restore 安全区，
/// 预览内容就位 → 迁移到当前 schema → 重建 person.json 投影。
pub async fn restore_swap_in(pool: &SqlitePool, ws_root: &Path, preview: &Path) -> Result<()> {
    // Validate the migrated preview while the original workspace is still usable.
    let staged =
        crate::adapters::sqlite::connect(&preview.join("aip.backup.sqlite"), false).await?;
    let checked = check_preview(&staged, preview).await;
    staged.close().await;
    checked?;

    let _guard = restore_lock(ws_root)?;
    let key = preview
        .file_name()
        .and_then(|x| x.to_str())
        .and_then(|x| x.strip_prefix("restore-"))
        .ok_or_else(|| AipError::Usage("预览路径无效".into()))?;
    if preview != ws_root.join("staging").join(format!("restore-{key}")) {
        return Err(AipError::Usage("预览目录不属于该工作区".into()));
    }
    for name in BACKUP_DIRS {
        std::fs::create_dir_all(preview.join(name))?;
    }
    pool.close().await;
    let mut tmp = tempfile::NamedTempFile::new_in(ws_root)?;
    use std::io::Write;
    tmp.write_all(key.as_bytes())?;
    tmp.as_file().sync_all()?;
    tmp.persist_noclobber(ws_root.join(JOURNAL))
        .map_err(|e| e.error)?;
    finish_restore(ws_root)
}

const JOURNAL: &str = ".restore-pending";
fn restore_lock(root: &Path) -> Result<std::fs::File> {
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(root.join(".restore-lock"))?;
    lock.try_lock()
        .map_err(|_| AipError::Busy("正在恢复工作区".into()))?;
    Ok(lock)
}
pub(super) fn recover(root: &Path) -> Result<()> {
    if !root.join(JOURNAL).try_exists()? {
        return Ok(());
    }
    let _guard = restore_lock(root)?;
    if root.join(JOURNAL).try_exists()? {
        finish_restore(root)?
    }
    Ok(())
}
fn finish_restore(root: &Path) -> Result<()> {
    let key = std::fs::read_to_string(root.join(JOURNAL))?;
    uuid::Uuid::parse_str(&key).map_err(|_| AipError::ImportInvalid("恢复日志无效".into()))?;
    let preview = root.join("staging").join(format!("restore-{key}"));
    let safety = root.join("backups").join(format!("pre-restore-{key}"));
    std::fs::create_dir_all(&safety)?;
    // Each rename consumes its source. A missing source with a live destination is already committed.
    for name in BACKUP_DIRS.iter().copied().chain(["aip.sqlite"]) {
        let db = name == "aip.sqlite";
        let src = preview.join(if db { "aip.backup.sqlite" } else { name });
        let dst = root.join(name);
        let old = safety.join(name);
        if !src.try_exists()? {
            if !dst.try_exists()? {
                return Err(AipError::ImportInvalid(format!("恢复缺少 {name}")));
            }
            continue;
        }
        if db {
            for side in ["aip.sqlite-wal", "aip.sqlite-shm"] {
                if root.join(side).try_exists()? {
                    std::fs::rename(root.join(side), safety.join(side))?;
                }
            }
        }
        if dst.try_exists()? {
            std::fs::create_dir_all(old.parent().unwrap())?;
            if old.try_exists()? {
                return Err(AipError::Conflict(format!("恢复目标冲突 {name}")));
            }
            std::fs::rename(&dst, old)?;
        }
        std::fs::create_dir_all(dst.parent().unwrap())?;
        std::fs::rename(src, dst)?;
    }
    #[cfg(unix)]
    sync_dir(root)?;
    std::fs::rename(root.join(JOURNAL), safety.join("restore-complete"))?;
    Ok(())
}

async fn check_preview(pool: &SqlitePool, preview: &Path) -> Result<()> {
    crate::adapters::sqlite::migrate(pool).await?;
    if sqlx::query_scalar::<_, String>("PRAGMA integrity_check")
        .fetch_one(pool)
        .await?
        != "ok"
        || sqlx::query("PRAGMA foreign_key_check")
            .fetch_optional(pool)
            .await?
            .is_some()
    {
        return Err(AipError::ImportInvalid("数据库完整性检查失败".into()));
    }
    let goals:Vec<(String,String,i64,String,i64)>=sqlx::query_as("SELECT id,person_id,revision,body,(SELECT count(*) FROM goal_events WHERE goal_id=g.id) FROM work_goals g").fetch_all(pool).await?;
    for (id, pid, rev, body, count) in goals {
        let goal: super::goal::Goal = serde_json::from_str(&body)?;
        if goal.id != id
            || goal.person_id != pid
            || goal.revision != rev
            || count != rev
            || goal.cursor > goal.plan.len()
            || goal
                .plan
                .iter()
                .any(|a| a.target >= goal.spec.targets.len())
        {
            return Err(AipError::ImportInvalid(format!("目标记录不一致 {id}")));
        }
    }
    let people: Vec<(String, String)> =
        sqlx::query_as("SELECT person_id, current_branch FROM people")
            .fetch_all(pool)
            .await?;
    for (pid, branch) in people {
        let dir = preview.join("people").join(&pid);
        std::fs::create_dir_all(&dir)?;
        let head: Option<(String,)> =
            sqlx::query_as("SELECT head_commit_id FROM branches WHERE person_id=? AND name=?")
                .bind(&pid)
                .bind(&branch)
                .fetch_optional(pool)
                .await?;
        let body = serde_json::json!({
            "schema_version": 1,
            "person_id": pid,
            "current_branch": branch,
            "head_commit_id": head.map(|h| h.0),
        });
        std::fs::write(
            dir.join("person.json"),
            serde_json::to_string_pretty(&body)?,
        )?;
    }

    Ok(())
}
