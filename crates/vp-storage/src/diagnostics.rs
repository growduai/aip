//! 日志与诊断。
//!
//! 依据 `v-people-single-machine-architecture-v1.2.md` §12 的 P6：
//! 「用户可以查看和管理所有本地数据」。
//!
//! 日志落在实例自己的 `data/logs/` 里：出了事要能查，
//! 但日志不能跑到别处去——它是本机的东西。

use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::error::StorageError;

/// 一条日志。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogEntry {
    /// 级别：`info` / `warn` / `error`。
    pub level: String,
    /// 内容。
    pub message: String,
    /// 什么时候写的。
    pub at: String,
}

/// 诊断报告。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiagnosticReport {
    /// 应用版本。
    pub app_version: String,
    /// 实例根目录。
    pub root: String,
    /// 数据库位置。
    pub database: String,
    /// 当前的 schema 版本。
    pub schema_version: i64,
    /// 内置迁移的最新版本。
    pub latest_schema_version: i64,
    /// 业务表数量。
    pub table_count: usize,
    /// 资产文件数。
    pub asset_files: usize,
    /// 资产字节数。
    pub asset_bytes: u64,
    /// 备份数量。
    pub backup_count: usize,
    /// 正在用的模型供应方。
    pub provider_id: String,
}

/// 日志目录。
fn 日志目录(root: &Path) -> PathBuf {
    root.join("data").join("logs")
}

/// 写一条日志。
///
/// 写不进去也不能把应用搞崩：日志是给人看的，
/// 不能因为磁盘满了就让数字人罢工。
pub fn write_log(root: &Path, level: &str, message: &str) -> Result<(), StorageError> {
    let 目录 = 日志目录(root);
    std::fs::create_dir_all(&目录)?;

    let 文件名 = format!("vpeople-{}.log", chrono::Utc::now().format("%Y-%m-%d"));
    let 行 = format!(
        "{} [{}] {}\n",
        chrono::Utc::now().to_rfc3339(),
        level.to_ascii_uppercase(),
        message
    );

    use std::io::Write;
    let mut 文件 = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(目录.join(文件名))?;
    文件.write_all(行.as_bytes())?;
    Ok(())
}

/// 读最近的日志，按时间倒序。
pub fn read_logs(root: &Path, limit: usize) -> Result<Vec<LogEntry>, StorageError> {
    let 目录 = 日志目录(root);
    if !目录.exists() {
        return Ok(Vec::new());
    }

    let mut 文件名列表: Vec<PathBuf> = std::fs::read_dir(&目录)?
        .filter_map(|项| 项.ok().map(|项| 项.path()))
        .filter(|路径| 路径.extension().map(|后缀| 后缀 == "log").unwrap_or(false))
        .collect();
    文件名列表.sort();

    let mut 条目 = Vec::new();
    for 路径 in 文件名列表.into_iter().rev() {
        let 原文 = std::fs::read_to_string(&路径)?;
        for 行 in 原文.lines().rev() {
            if let Some(记录) = 解析日志行(行) {
                // 已经是「新的在前」地读，直接往后接就行。
                条目.push(记录);
                if 条目.len() >= limit {
                    return Ok(条目);
                }
            }
        }
    }
    Ok(条目)
}

/// 解析一行日志。
fn 解析日志行(行: &str) -> Option<LogEntry> {
    // 格式：`<时刻> [级别] <内容>`
    let 头 = 行.split_once(" [")?;
    let 级别与内容 = 头.1.split_once("] ")?;
    Some(LogEntry {
        level: 级别与内容.0.to_ascii_lowercase(),
        message: 级别与内容.1.to_string(),
        at: 头.0.to_string(),
    })
}

/// 出一份诊断报告。
///
/// 报告只读不改：诊断是给人看现状的，不是给人改数据的。
pub fn diagnose(
    root: &Path,
    conn: &Connection,
    app_version: &str,
    provider_id: &str,
) -> Result<DiagnosticReport, StorageError> {
    let 数据库 = crate::bootstrap::database_path(root);
    let schema_version = crate::sqlite::current_schema_version(conn)?;
    let latest_schema_version = crate::sqlite::migrations()
        .last()
        .map(|迁移| 迁移.version)
        .unwrap_or(0);
    let table_count = crate::sqlite::user_tables(conn).len();

    let (asset_files, asset_bytes) = 统计目录(&root.join("data").join("assets"))?;
    let backup_count = crate::backup::list_backups(root)
        .map(|列表| 列表.len())
        .unwrap_or(0);

    Ok(DiagnosticReport {
        app_version: app_version.to_string(),
        root: root.to_string_lossy().to_string(),
        database: 数据库.to_string_lossy().to_string(),
        schema_version,
        latest_schema_version,
        table_count,
        asset_files,
        asset_bytes,
        backup_count,
        provider_id: provider_id.to_string(),
    })
}

/// 统计一个目录里的文件数与字节数。
fn 统计目录(目录: &Path) -> Result<(usize, u64), StorageError> {
    if !目录.exists() {
        return Ok((0, 0));
    }

    let mut 文件数 = 0usize;
    let mut 字节数 = 0u64;
    for 项 in std::fs::read_dir(目录)? {
        let 项 = 项?;
        let 路径 = 项.path();
        if 路径.is_dir() {
            let (子文件, 子字节) = 统计目录(&路径)?;
            文件数 += 子文件;
            字节数 += 子字节;
        } else {
            文件数 += 1;
            字节数 += std::fs::metadata(&路径)?.len();
        }
    }
    Ok((文件数, 字节数))
}
