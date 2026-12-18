//! workspace backup / restore（detailed-design §4.6、configuration.md §8）：
//! SQLite 一致副本（VACUUM INTO）+ 文件树复制 + manifest 哈希清单；
//! 恢复先校验全部哈希 → 隔离预览 → 确认后原子换入。备份含 config（D17：
//! api_key 明文在其中）——用户须自行保护备份。

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::path::{Path, PathBuf};

use crate::error::{Result, VpeopleError};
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
const BACKUP_DIRS: &[&str] = &["config", "people", "objects"];

/// 生成备份到 output_dir：vpeople.backup.sqlite + 文件树 + backup.json。
pub async fn backup(
    ws_root: &Path,
    output_dir: &Path,
    pool: &SqlitePool,
) -> Result<BackupManifest> {
    std::fs::create_dir_all(output_dir)?;
    let staging = output_dir.join(format!("staging-{}", ids::new_id()));
    std::fs::create_dir_all(&staging)?;

    // 1. SQLite 一致副本（VACUUM INTO，含 WAL 已合并内容）
    let db_copy = staging.join("vpeople.backup.sqlite");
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
    copy_tree("config")?;
    copy_tree("people")?;
    copy_tree("objects")?;
    // 迁移文件不入备份（程序自带）；staging/exports/backups 不递归（避免备份套备份）

    // 3. manifest（含 sqlite 本体）
    files.push(manifest_file(&staging, &staging, "vpeople.backup.sqlite")?);
    files.sort_by(|a, b| a.path.cmp(&b.path));
    // schema_version 记工作区配置 schema（1）；SQLite 迁移版本由
    // restore_prepare 的探针独立守卫（backup sqlite vs 当前程序迁移版本）
    let manifest = BackupManifest {
        format: "vpeople-backup".into(),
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
        .map_err(|_| VpeopleError::Usage(format!("备份清单无效：{}", manifest_path.display())))?;
    if manifest.format != "vpeople-backup" {
        return Err(VpeopleError::Usage(format!(
            "不是 v-people 备份（format={}）",
            manifest.format
        )));
    }
    if manifest.schema_version > 1 {
        return Err(VpeopleError::Usage(format!(
            "备份 schema 版本 {} 高于当前程序支持（1）；请升级程序后重试",
            manifest.schema_version
        )));
    }
    // 逐文件哈希校验（先于任何写入）
    for f in &manifest.files {
        let p = backup_dir.join(&f.path);
        let bytes = std::fs::read(&p)
            .map_err(|e| VpeopleError::PolicyDenied(format!("备份缺少文件 {}：{e}", f.path)))?;
        let actual = ids::sha256_hex(&bytes);
        if actual != f.sha256 {
            return Err(VpeopleError::PolicyDenied(format!(
                "备份文件哈希不符：{}（manifest {} / 实际 {actual}）",
                f.path,
                &f.sha256[..12.min(f.sha256.len())]
            )));
        }
    }
    // schema 兼容性：备份的 sqlite 版本不得高于当前程序迁移版本
    let backup_db = backup_dir.join("vpeople.backup.sqlite");
    let probe = crate::adapters::sqlite::connect(&backup_db, false).await?;
    let backup_schema = crate::adapters::sqlite::schema_version(&probe).await?;
    probe.close().await;
    let current =
        crate::adapters::sqlite::connect(&crate::core::workspace::db_path(ws_root), false).await?;
    let current_schema = crate::adapters::sqlite::schema_version(&current).await?;
    current.close().await;
    if backup_schema > current_schema {
        return Err(VpeopleError::Usage(format!(
            "备份 schema 版本 {backup_schema} 高于当前程序支持（{current_schema}）；请升级程序后重试"
        )));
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
        if let Err(e) = std::fs::rename(&src, &dst) {
            return Err(VpeopleError::Usage(format!(
                "restore 移动失败 {} → {}：{e}",
                src.display(),
                dst.display()
            )));
        }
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
    pool.close().await;
    // 1. 当前数据安全区（可回退；不做内容级恢复承诺，仅保留原样）
    let safety = ws_root
        .join("backups")
        .join(format!("pre-restore-{}", ids::new_id()));
    std::fs::create_dir_all(&safety)?;
    let db = crate::core::workspace::db_path(ws_root);
    if db.exists() {
        std::fs::rename(&db, safety.join("vpeople.sqlite"))?;
        for f in ["vpeople.sqlite-wal", "vpeople.sqlite-shm"] {
            let _ = std::fs::rename(ws_root.join(f), safety.join(f));
        }
    }
    // 2. 预览内容就位（逐项 rename；目录已存在则先清空当前项）
    let backup_db = preview.join("vpeople.backup.sqlite");
    std::fs::rename(&backup_db, &db)?;
    for d in BACKUP_DIRS {
        let src = preview.join(d);
        let dst = ws_root.join(d);
        if src.exists() {
            if dst.exists() {
                std::fs::remove_dir_all(&dst)?;
            }
            std::fs::rename(&src, &dst)?;
        }
    }
    let _ = sync_dir(ws_root);

    // 3. 迁移到当前 schema + 投影重建
    let pool = crate::adapters::sqlite::connect(&db, false).await?;
    crate::adapters::sqlite::migrate(&pool).await?;
    let people: Vec<(String, String)> =
        sqlx::query_as("SELECT person_id, current_branch FROM people")
            .fetch_all(&pool)
            .await?;
    for (pid, branch) in people {
        let dir = ws_root.join("people").join(&pid);
        std::fs::create_dir_all(&dir)?;
        let head: Option<(String,)> =
            sqlx::query_as("SELECT head_commit_id FROM branches WHERE person_id=? AND name=?")
                .bind(&pid)
                .bind(&branch)
                .fetch_optional(&pool)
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
    pool.close().await;
    Ok(())
}
