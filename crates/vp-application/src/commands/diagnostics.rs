//! 诊断与日志命令。
//!
//! 依据 `docs/v-people-single-machine-architecture-v1.2.md` §12 的 P6：
//! 「用户可以查看和管理所有本地数据」——出了事要能查。
//!
//! 诊断是**只读**的：它给人看现状，不给人改数据。

use serde::Serialize;
use vp_domain::ports::MaintenanceRepository;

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

/// 诊断命令。
pub struct 诊断命令<'a> {
    maintenance: &'a dyn MaintenanceRepository,
}

impl<'a> 诊断命令<'a> {
    /// 造一个诊断命令。
    pub fn new(maintenance: &'a dyn MaintenanceRepository) -> Self {
        Self { maintenance }
    }

    /// 出一份诊断报告。
    pub fn 出报告(&self, app_version: &str, provider_id: &str) -> Result<DiagnosticReportDto, String> {
        let 报告 = self
            .maintenance
            .diagnose(app_version, provider_id)
            .map_err(to_string)?;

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
    pub fn 列日志(&self, limit: usize) -> Result<Vec<LogEntryDto>, String> {
        let 日志 = self.maintenance.read_logs(limit).map_err(to_string)?;
        Ok(日志
            .into_iter()
            .map(|条目| LogEntryDto {
                level: 条目.level,
                message: 条目.message,
                at: 条目.at,
            })
            .collect())
    }

    /// 写一条日志。
    ///
    /// 写日志失败不该把应用搞崩：日志是给人看的。
    pub fn 写日志(&self, level: &str, message: &str) {
        let _ = self.maintenance.write_log(level, message);
    }
}

/// 把错误转成前端可读的字符串。
fn to_string<E: std::fmt::Display>(错误: E) -> String {
    错误.to_string()
}
