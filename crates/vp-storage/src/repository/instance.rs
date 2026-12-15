//! 实例级端口的存储实现：向导、备份、诊断与日志。
//!
//! 这些端口在 `vp_domain::ports` 里定义（`SetupRepository`、
//! `MaintenanceRepository`），实现住在这里——编排层只认接口。
//!
//! 与别的仓储不同，这里以**实例根目录**为入口，而不是以连接为入口：
//! 备份要打包数据库、资产与配置，诊断要数文件、看目录，
//! 都不是某张表能回答的问题。

use std::path::{Path, PathBuf};

use vp_domain::instance::{
    BackupInfo, DiagnosticBundle, DiagnosticReport, DiagnosticTask, InstanceExport,
    InstancePaths, LogEntry, SetupStatus,
};
use vp_domain::ports::{MaintenanceRepository, RepositoryError, SetupRepository};

use crate::error::StorageError;
use crate::{backup, bootstrap, diagnostics, setup, sqlite};

/// 把存储层错误包装成仓储错误。
///
/// `RepositoryError` 定义在领域层，不应依赖具体存储，
/// 因此这里做显式转换而不是实现 `From`。
fn storage_err(error: StorageError) -> RepositoryError {
    RepositoryError::Storage(error.to_string())
}

/// 向导端口的存储实现。
#[derive(Debug, Clone)]
pub struct OwnedSetupRepository {
    root: PathBuf,
}

impl OwnedSetupRepository {
    /// 绑定一个实例根目录。
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }
}

impl SetupRepository for OwnedSetupRepository {
    fn setup_status(&self) -> Result<SetupStatus, RepositoryError> {
        setup::setup_status(&self.root).map_err(storage_err)
    }

    fn complete_setup(&self) -> Result<(), RepositoryError> {
        setup::complete_setup(&self.root).map_err(storage_err)
    }

    fn rename_person(&self, display_name: &str) -> Result<(), RepositoryError> {
        setup::rename_person(&self.root, display_name).map_err(storage_err)
    }
}

/// 备份与诊断端口的存储实现。
#[derive(Debug, Clone)]
pub struct OwnedMaintenanceRepository {
    root: PathBuf,
}

impl OwnedMaintenanceRepository {
    /// 绑定一个实例根目录。
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// 打开实例数据库。
    ///
    /// 备份要的是**一致快照**（`VACUUM INTO`），诊断要读表数与
    /// schema 版本——两样都得走数据库，不能只看文件。
    fn 打开数据库(&self) -> Result<rusqlite::Connection, RepositoryError> {
        sqlite::open_database(&bootstrap::database_path(&self.root)).map_err(storage_err)
    }
}

impl MaintenanceRepository for OwnedMaintenanceRepository {
    fn create_backup(&self) -> Result<BackupInfo, RepositoryError> {
        let 连接 = self.打开数据库()?;
        backup::create_backup(&self.root, &连接).map_err(|错误| {
            RepositoryError::Storage(错误.to_string())
        })
    }

    fn list_backups(&self) -> Result<Vec<BackupInfo>, RepositoryError> {
        backup::list_backups(&self.root).map_err(|错误| {
            RepositoryError::Storage(错误.to_string())
        })
    }

    fn stage_restore(&self, backup_id: &str) -> Result<(), RepositoryError> {
        backup::stage_restore(&self.root, backup_id).map_err(|错误| {
            RepositoryError::Storage(错误.to_string())
        })
    }

    fn export_instance(&self) -> Result<InstanceExport, RepositoryError> {
        let 连接 = self.打开数据库()?;
        backup::export_instance(&self.root, &连接).map_err(|错误| {
            RepositoryError::Storage(错误.to_string())
        })
    }

    fn import_instance(&self, package_path: &str) -> Result<BackupInfo, RepositoryError> {
        backup::import_package(&self.root, Path::new(package_path)).map_err(|错误| {
            RepositoryError::Storage(错误.to_string())
        })
    }

    fn export_diagnostic_bundle(
        &self,
        bundle: &DiagnosticBundle,
    ) -> Result<String, RepositoryError> {
        diagnostics::导出诊断包(&self.root, bundle).map_err(storage_err)
    }

    fn recent_task_summaries(&self, limit: usize) -> Result<Vec<DiagnosticTask>, RepositoryError> {
        let 连接 = self.打开数据库()?;
        diagnostics::最近任务摘要(&连接, limit).map_err(storage_err)
    }

    fn clear_logs(&self) -> Result<(), RepositoryError> {
        diagnostics::清空日志(&self.root).map_err(storage_err)
    }

    fn diagnose(
        &self,
        app_version: &str,
        provider_id: &str,
    ) -> Result<DiagnosticReport, RepositoryError> {
        let 连接 = self.打开数据库()?;
        diagnostics::diagnose(&self.root, &连接, app_version, provider_id).map_err(storage_err)
    }

    fn write_log(&self, level: &str, message: &str) -> Result<(), RepositoryError> {
        diagnostics::write_log(&self.root, level, message).map_err(storage_err)
    }

    fn read_logs(&self, limit: usize) -> Result<Vec<LogEntry>, RepositoryError> {
        diagnostics::read_logs(&self.root, limit).map_err(storage_err)
    }

    fn instance_paths(&self) -> Result<InstancePaths, RepositoryError> {
        let root = &self.root;
        let data = root.join("data");

        Ok(InstancePaths {
            root: root.to_string_lossy().to_string(),
            database: bootstrap::database_path(root).to_string_lossy().to_string(),
            assets: data.join("assets").to_string_lossy().to_string(),
            models: data.join("models").to_string_lossy().to_string(),
            logs: data.join("logs").to_string_lossy().to_string(),
            backups: data.join("backups").to_string_lossy().to_string(),
            exports: data.join("exports").to_string_lossy().to_string(),
        })
    }
}
