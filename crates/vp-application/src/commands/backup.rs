//! 备份、恢复与实例迁移命令。
//!
//! 依据 `docs/v-people-single-machine-architecture-v1.2.md` §12 的 P6：
//! 「可以完整备份并恢复到另一台机器」「应用升级不破坏用户数据」。
//!
//! **恢复要重启之后才生效**：应用开着数据库的时候把它换掉，
//! 连接会拿着旧文件继续跑。命令先把备份摊到待恢复区，
//! 下次启动时组合根会应用它。导入外来包（迁移）走同一条路。

use serde::Serialize;
use vp_domain::instance::RestoreResult;
use vp_domain::ports::MaintenanceRepository;

/// 一份备份的说明。
#[derive(Debug, Clone, Serialize)]
pub struct BackupDto {
    /// 备份标识。
    pub backup_id: String,
    /// 创建时刻。
    pub created_at: String,
    /// 备份时的 schema 版本。
    pub schema_version: i64,
    /// 数据库快照的字节数。
    pub database_bytes: u64,
    /// 资产与配置的字节数。
    pub asset_bytes: u64,
    /// 备份目录的绝对路径。
    pub path: String,
}

/// 导出实例的结果。
#[derive(Debug, Clone, Serialize)]
pub struct ExportInstanceDto {
    /// 导出同批建的那份备份。
    pub backup: BackupDto,
    /// 导出包的落盘位置——界面上要把「去哪拿」说给人听。
    pub exported_path: String,
}

/// 恢复结果。
#[derive(Debug, Clone, Serialize)]
pub struct RestoreResultDto {
    /// 被应用的备份标识。
    pub backup_id: String,
    /// 引用完整性检查中缺失的文件。
    pub missing_files: Vec<String>,
}

/// 备份命令。
pub struct 备份命令<'a> {
    maintenance: &'a dyn MaintenanceRepository,
}

impl<'a> 备份命令<'a> {
    /// 造一个备份命令。
    pub fn new(maintenance: &'a dyn MaintenanceRepository) -> Self {
        Self { maintenance }
    }

    /// 建一份备份。
    pub fn 建备份(&self) -> Result<BackupDto, String> {
        let 备份 = self.maintenance.create_backup().map_err(to_string)?;
        Ok(to_dto(备份))
    }

    /// 列出全部备份。
    pub fn 列备份(&self) -> Result<Vec<BackupDto>, String> {
        let 列表 = self.maintenance.list_backups().map_err(to_string)?;
        Ok(列表.into_iter().map(to_dto).collect())
    }

    /// 恢复某个备份。
    ///
    /// 返回一句给用户看的话：恢复什么时候生效，得说清楚。
    pub fn 恢复(&self, backup_id: &str) -> Result<String, String> {
        self.maintenance.stage_restore(backup_id).map_err(to_string)?;
        Ok(format!("备份 {backup_id} 已就位，重启应用后恢复生效。"))
    }

    /// 导出实例：建一份完整备份，把包拷进导出目录。
    ///
    /// 返回导出包的位置——界面要把「去哪拿」说给人听。
    pub fn 导出实例(&self) -> Result<ExportInstanceDto, String> {
        let 导出 = self.maintenance.export_instance().map_err(to_string)?;
        Ok(ExportInstanceDto {
            backup: to_dto(导出.backup),
            exported_path: 导出.exported_path,
        })
    }

    /// 导入一个实例包：校验外来包，摊进待恢复区。
    ///
    /// 返回包的清单——「这是哪一时点的包、什么 schema」由界面拼着说。
    /// 与恢复一样，重启后才生效；重启后当前数据会被包里的覆盖。
    pub fn 导入实例(&self, 包路径: &str) -> Result<BackupDto, String> {
        let 清单 = self
            .maintenance
            .import_instance(包路径)
            .map_err(to_string)?;
        Ok(to_dto(清单))
    }

    /// 把本次启动应用的恢复结果摆成前端要的形状。
    ///
    /// 恢复发生在启动时，界面上得说一声——尤其是**缺文件**的时候
    /// （`docs/v-people-single-machine-architecture-v1.2.md` §10.2 第 6 步）。
    pub fn 本次恢复结果(结果: Option<&RestoreResult>) -> Option<RestoreResultDto> {
        结果.map(|结果| RestoreResultDto {
            backup_id: 结果.backup_id.clone(),
            missing_files: 结果.missing_files.clone(),
        })
    }
}

/// 备份信息转成前端要的形状。
fn to_dto(备份: vp_domain::instance::BackupInfo) -> BackupDto {
    BackupDto {
        backup_id: 备份.backup_id,
        created_at: 备份.created_at,
        schema_version: 备份.schema_version,
        database_bytes: 备份.database_bytes,
        asset_bytes: 备份.asset_bytes,
        path: 备份.path,
    }
}

/// 把错误转成前端可读的字符串。
fn to_string<E: std::fmt::Display>(错误: E) -> String {
    错误.to_string()
}
