//! 诊断与日志命令。
//!
//! 依据 `v-people-single-machine-architecture-v1.2.md` §12 的 P6：
//! 「用户可以查看和管理所有本地数据」——出了事要能查。
//!
//! 诊断是**只读**的：它给人看现状，不给人改数据。

use serde::Serialize;
use tauri::State;
use vp_provider::ModelAdapter;
use vp_storage::diagnostics::{self, LogEntry};

use crate::AppState;

/// 诊断报告。
#[derive(Debug, Clone, Serialize)]
pub struct DiagnosticReportDto {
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

/// 一条日志。
#[derive(Debug, Clone, Serialize)]
pub struct LogEntryDto {
    /// 级别。
    pub level: String,
    /// 内容。
    pub message: String,
    /// 什么时候写的。
    pub at: String,
}

/// 出一份诊断报告。
#[tauri::command]
pub fn get_diagnostics(state: State<'_, AppState>) -> Result<DiagnosticReportDto, String> {
    get_diagnostics_of(&state)
}

/// 出一份诊断报告。
pub fn get_diagnostics_of(state: &AppState) -> Result<DiagnosticReportDto, String> {
    let root = state.instance.root.clone();
    let conn = vp_storage::sqlite::open_database(&vp_storage::bootstrap::database_path(&root))
        .map_err(|错误| 错误.to_string())?;

    let 报告 = diagnostics::diagnose(
        &root,
        &conn,
        env!("CARGO_PKG_VERSION"),
        state.provider.provider_id(),
    )
    .map_err(|错误| 错误.to_string())?;

    Ok(DiagnosticReportDto {
        app_version: 报告.app_version,
        root: 报告.root,
        database: 报告.database,
        schema_version: 报告.schema_version,
        latest_schema_version: 报告.latest_schema_version,
        table_count: 报告.table_count,
        asset_files: 报告.asset_files,
        asset_bytes: 报告.asset_bytes,
        backup_count: 报告.backup_count,
        provider_id: 报告.provider_id,
    })
}

/// 列出最近的日志。
#[tauri::command]
pub fn list_logs(state: State<'_, AppState>, limit: Option<usize>) -> Result<Vec<LogEntryDto>, String> {
    list_logs_of(&state, limit.unwrap_or(100))
}

/// 列出最近的日志。
pub fn list_logs_of(state: &AppState, limit: usize) -> Result<Vec<LogEntryDto>, String> {
    let 日志 = diagnostics::read_logs(&state.instance.root, limit).map_err(|错误| 错误.to_string())?;
    Ok(日志.into_iter().map(to_dto).collect())
}

/// 写一条日志。
pub fn 记日志(state: &AppState, level: &str, message: &str) {
    // 写日志失败不该把应用搞崩：日志是给人看的。
    let _ = diagnostics::write_log(&state.instance.root, level, message);
}

/// 日志转成前端要的形状。
fn to_dto(条目: LogEntry) -> LogEntryDto {
    LogEntryDto {
        level: 条目.level,
        message: 条目.message,
        at: 条目.at,
    }
}
