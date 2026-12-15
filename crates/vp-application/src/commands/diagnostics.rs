//! 诊断与日志命令。
//!
//! 依据 `docs/v-people-single-machine-architecture-v1.2.md` §12 的 P6：
//! 「用户可以查看和管理所有本地数据」——出了事要能查。
//!
//! 诊断是**只读**的：它给人看现状，不给人改数据。

use serde::Serialize;
use vp_domain::instance::{DiagnosticBundle, DiagnosticTask, EnginePin};
use vp_domain::ports::{MaintenanceRepository, SettingsRepository};

use crate::services::engine::核对过的仓;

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

    /// 清空日志。
    ///
    /// 界面上要先确认再调这里：删了就没了。
    pub fn 清空日志(&self) -> Result<(), String> {
        self.maintenance.clear_logs().map_err(to_string)
    }
}

/// 诊断包命令。
///
/// 装配诊断包要动三个仓：报告与日志在 maintenance，
/// 脱敏的配置结构在 settings，引擎钉住是本仓的常量表。
/// **脱敏在这里做完**（产品化设计 §9.2）：写包的只管落盘，
/// 谁装配谁担保里面没有密钥、地址与源资料。
pub struct 诊断包命令<'a> {
    maintenance: &'a dyn MaintenanceRepository,
    settings: &'a dyn SettingsRepository,
}

impl<'a> 诊断包命令<'a> {
    /// 造一个诊断包命令。
    pub fn new(
        maintenance: &'a dyn MaintenanceRepository,
        settings: &'a dyn SettingsRepository,
    ) -> Self {
        Self {
            maintenance,
            settings,
        }
    }

    /// 装配并导出诊断包，返回包的落盘位置。
    ///
    /// `带日志` 是用户勾的：日志片段**默认不带**——本机优先，
    /// 用户不点头就不往外多给东西。
    pub fn 出诊断包(
        &self,
        app_version: &str,
        provider_id: &str,
        带日志: bool,
    ) -> Result<String, String> {
        let 报告 = self
            .maintenance
            .diagnose(app_version, provider_id)
            .map_err(to_string)?;

        let 供应方摘要 = self
            .settings
            .list_providers()
            .map_err(to_string)?
            .into_iter()
            .map(|供应方| vp_domain::instance::DiagnosticProvider {
                kind: 序列化种类(&供应方.kind),
                local: 供应方.config.get("local").map(|值| 值 == "true").unwrap_or(false),
                enabled: 供应方.enabled,
            })
            .collect();

        // 配置结构只带布尔开关：键名带上能力名，支持的人才知道是哪个能力的开关。
        let mut 开关 = Vec::new();
        for 配置 in self.settings.list_capability_configs(None).map_err(to_string)? {
            let mut 项: Vec<(String, bool)> = 配置
                .config
                .into_iter()
                .filter(|(_, 值)| 值 == "true" || 值 == "false")
                .map(|(键, 值)| (format!("{}.{}", 配置.capability, 键), 值 == "true"))
                .collect();
            开关.append(&mut 项);
        }

        let 档案数 = self
            .settings
            .list_model_profiles(None)
            .map_err(to_string)?
            .len();

        let 引擎 = 核对过的仓
            .iter()
            .map(|(仓名, _, 提交)| EnginePin {
                name: (*仓名).to_string(),
                commit: (*提交).to_string(),
            })
            .collect();

        let 日志 = if 带日志 {
            Some(self.maintenance.read_logs(200).map_err(to_string)?)
        } else {
            None
        };

        // 最近任务走 maintenance 自己的账——跨人的，不按人筛。
        let 任务: Vec<DiagnosticTask> = self
            .maintenance
            .recent_task_summaries(20)
            .map_err(to_string)?;

        let 包 = DiagnosticBundle {
            report: 报告,
            os: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
            generated_at: chrono::Utc::now().to_rfc3339(),
            engines: 引擎,
            config: vp_domain::instance::DiagnosticConfigSummary {
                switches: 开关,
                providers: 供应方摘要,
                model_profile_count: 档案数,
            },
            recent_tasks: 任务,
            logs: 日志,
        };

        self.maintenance
            .export_diagnostic_bundle(&包)
            .map_err(to_string)
    }
}

/// 供应方种类的序列化名（llm / tts / …）：与前端看到的词一致。
fn 序列化种类(kind: &vp_domain::settings::ProviderKind) -> String {
    serde_json::to_value(kind)
        .ok()
        .and_then(|值| 值.as_str().map(str::to_string))
        .unwrap_or_else(|| format!("{kind:?}"))
}

/// 把错误转成前端可读的字符串。
fn to_string<E: std::fmt::Display>(错误: E) -> String {
    错误.to_string()
}
