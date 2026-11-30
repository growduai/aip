//! 备份与恢复命令。
//!
//! 依据 `v-people-single-machine-architecture-v1.2.md` §12 的 P6：
//! 「可以完整备份并恢复到另一台机器」「应用升级不破坏用户数据」。
//!
//! 文件级的事在存储层做（`vp_storage::backup`），这里只是把它
//! 接到界面上——组合根知道实例根目录与数据库在哪。

use serde::Serialize;
use tauri::State;
use vp_storage::backup::{self, BackupInfo};

use crate::AppState;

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

/// 建一份备份。
#[tauri::command]
pub fn create_backup(state: State<'_, AppState>) -> Result<BackupDto, String> {
    create_backup_of(&state)
}

/// 建一份备份。
pub fn create_backup_of(state: &AppState) -> Result<BackupDto, String> {
    let root = state.instance.root.clone();
    let conn = vp_storage::sqlite::open_database(&vp_storage::bootstrap::database_path(&root))
        .map_err(|错误| 错误.to_string())?;

    let 备份 = backup::create_backup(&root, &conn).map_err(to_string)?;
    Ok(to_dto(备份))
}

/// 列出全部备份。
#[tauri::command]
pub fn list_backups(state: State<'_, AppState>) -> Result<Vec<BackupDto>, String> {
    list_backups_of(&state)
}

/// 列出全部备份。
pub fn list_backups_of(state: &AppState) -> Result<Vec<BackupDto>, String> {
    let 列表 = backup::list_backups(&state.instance.root).map_err(to_string)?;
    Ok(列表.into_iter().map(to_dto).collect())
}

/// 恢复某个备份。
///
/// 恢复**要重启之后才生效**：应用开着数据库的时候把它换掉，
/// 连接会拿着旧文件继续跑。命令先把备份摊到待恢复区，
/// 下次启动时应用层会应用它。
#[tauri::command]
pub fn restore_backup(state: State<'_, AppState>, backup_id: String) -> Result<String, String> {
    restore_backup_of(&state, &backup_id)
}

/// 恢复某个备份。
pub fn restore_backup_of(state: &AppState, backup_id: &str) -> Result<String, String> {
    backup::stage_restore(&state.instance.root, backup_id).map_err(to_string)?;
    Ok(format!(
        "备份 {backup_id} 已就位，重启应用后恢复生效。"
    ))
}

/// 备份信息转成前端要的形状。
fn to_dto(备份: BackupInfo) -> BackupDto {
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
fn to_string<E: std::fmt::Display>(error: E) -> String {
    error.to_string()
}

/// 恢复结果。
#[derive(Debug, Clone, Serialize)]
pub struct RestoreResultDto {
    /// 被应用的备份标识。
    pub backup_id: String,
    /// 引用完整性检查中缺失的文件。
    pub missing_files: Vec<String>,
}

/// 本次启动应用的恢复结果。
///
/// 恢复发生在启动时，界面上得说一声——尤其是**缺文件**的时候
/// （`v-people-single-machine-architecture-v1.2.md` §10.2 第 6 步）。
#[tauri::command]
pub fn get_restore_result(
    state: State<'_, AppState>,
) -> Result<Option<RestoreResultDto>, String> {
    get_restore_result_of(&state)
}

/// 本次启动应用的恢复结果。
pub fn get_restore_result_of(state: &AppState) -> Result<Option<RestoreResultDto>, String> {
    Ok(state.恢复结果.as_ref().map(|结果| RestoreResultDto {
        backup_id: 结果.backup_id.clone(),
        missing_files: 结果.缺失文件.clone(),
    }))
}
