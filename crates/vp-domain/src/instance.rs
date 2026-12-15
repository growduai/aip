//! 实例级结构：向导状态、备份信息、诊断报告、日志与恢复结果。
//!
//! 这些是**实例**的事，不是某个聚合的事：它们不挂在数字人、
//! 知识库或任务下面，而是整个实例的运行状况。
//!
//! 放在领域层，是因为端口接口要提到它们
//! （`vp_domain::ports` 里的 `SetupRepository` 与 `MaintenanceRepository`），
//! 而端口属于领域层——具体怎么存是存储层的事
//! （`docs/kernel.md` §8.1 约束 3、约束 5）。

use serde::{Deserialize, Serialize};

/// 首次启动向导的状态。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetupStatus {
    /// 是否已经不需要走向导了。
    ///
    /// 三种情况都算「不需要」：向导走过并标记了、实例里已经有内容
    /// （说明它是向导出现之前就在用的旧实例）、或者本来就不是新实例。
    pub setup_completed: bool,
    /// 数字人当前显示名。
    pub display_name: String,
    /// 数字人标识。
    pub person_id: String,
    /// 实例根目录。
    pub root: String,
    /// 当前数据库 schema 版本。
    pub schema_version: i64,
}

/// 一份备份的说明。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupInfo {
    /// 备份标识（也是文件名去掉 .zip）。
    pub backup_id: String,
    /// 创建时刻。
    pub created_at: String,
    /// 备份时的 schema 版本。
    pub schema_version: i64,
    /// 数据库快照的字节数。
    pub database_bytes: u64,
    /// 资产与配置的字节数。
    pub asset_bytes: u64,
    /// 备份包的绝对路径。
    pub path: String,
}

/// 恢复的结果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestoreResult {
    /// 被应用的备份标识。
    pub backup_id: String,
    /// 引用完整性检查中缺失的文件。
    ///
    /// 空数组表示引用都完整。缺文件说明「恢复成功」并不完全——
    /// 库里的产物指向的文件没回来，得让人知道。
    pub missing_files: Vec<String>,
}

/// 实例的目录清单。
///
/// `docs/ui.md` §4.8「数据管理」要展示这七个位置：实例目录、数据库、
/// 文件资产、模型文件、日志、备份与导出。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstancePaths {
    /// 实例根目录。
    pub root: String,
    /// SQLite 数据库位置。
    pub database: String,
    /// 文件资产目录。
    pub assets: String,
    /// 模型文件目录。
    pub models: String,
    /// 日志目录。
    pub logs: String,
    /// 备份目录。
    pub backups: String,
    /// 导出目录：导出的实例包落在这里，用户从这里拿走文件。
    pub exports: String,
}

/// 导出实例的结果。
///
/// **迁移的载体就是备份包**（`docs/v-people-single-machine-architecture-v1.2.md`
/// §10.1 的 zip）：导出不另搞一种格式——两种格式意味着两套校验，
/// 哪一套都可能先烂。所以导出同批建一份备份，再把包拷进导出目录。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InstanceExport {
    /// 导出同批建的那份备份：包里有什么、多大、哪个 schema，都在里面。
    pub backup: BackupInfo,
    /// 导出包的落盘位置——用户从这里拿走文件。
    pub exported_path: String,
}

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
