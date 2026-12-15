//! 备份与恢复命令：Tauri 适配层。
//!
//! 规则在 `vp_application::commands::backup`（`docs/kernel.md` §9）。
//! 这一层只做三件事：取状态、装配依赖、转发。

use tauri::State;

use crate::AppState;

/// 备份与恢复的形状从命令层来——它们是前后端之间的词汇。
pub use vp_application::commands::backup::{BackupDto, RestoreResultDto};

/// 建一份备份。
#[tauri::command]
pub fn create_backup(state: State<'_, AppState>) -> Result<BackupDto, String> {
    create_backup_of(&state)
}

/// 建一份备份。
pub fn create_backup_of(state: &AppState) -> Result<BackupDto, String> {
    vp_application::commands::backup::备份命令::new(&state.maintenance).建备份()
}

/// 列出全部备份。
#[tauri::command]
pub fn list_backups(state: State<'_, AppState>) -> Result<Vec<BackupDto>, String> {
    list_backups_of(&state)
}

/// 列出全部备份。
pub fn list_backups_of(state: &AppState) -> Result<Vec<BackupDto>, String> {
    vp_application::commands::backup::备份命令::new(&state.maintenance).列备份()
}

/// 恢复某个备份。
///
/// 恢复**要重启之后才生效**：应用开着数据库的时候把它换掉，
/// 连接会拿着旧文件继续跑。命令先把备份摊到待恢复区，
/// 下次启动时组合根会应用它。
#[tauri::command]
pub fn restore_backup(state: State<'_, AppState>, backup_id: String) -> Result<String, String> {
    restore_backup_of(&state, &backup_id)
}

/// 恢复某个备份。
pub fn restore_backup_of(state: &AppState, backup_id: &str) -> Result<String, String> {
    vp_application::commands::backup::备份命令::new(&state.maintenance).恢复(backup_id)
}

/// 导出实例的结果从命令层来——它是前后端之间的词汇。
pub use vp_application::commands::backup::ExportInstanceDto;

/// 导出实例：建一份完整备份，把包拷进导出目录。
#[tauri::command]
pub fn export_instance(state: State<'_, AppState>) -> Result<ExportInstanceDto, String> {
    export_instance_of(&state)
}

/// 导出实例。
pub fn export_instance_of(state: &AppState) -> Result<ExportInstanceDto, String> {
    vp_application::commands::backup::备份命令::new(&state.maintenance).导出实例()
}

/// 导入实例包：校验外来包，摊进待恢复区。
///
/// 与恢复一样**重启后才生效**；包从别的机器来，
/// 校验不过（格式、校验和、schema、条目名）就不摊。
#[tauri::command]
pub fn import_instance(
    state: State<'_, AppState>,
    package_path: String,
) -> Result<BackupDto, String> {
    import_instance_of(&state, &package_path)
}

/// 导入实例包。
pub fn import_instance_of(state: &AppState, package_path: &str) -> Result<BackupDto, String> {
    vp_application::commands::backup::备份命令::new(&state.maintenance).导入实例(package_path)
}

/// 本次启动应用的恢复结果。
///
/// 恢复发生在启动时，界面上得说一声——尤其是**缺文件**的时候
/// （`docs/v-people-single-machine-architecture-v1.2.md` §10.2 第 6 步）。
#[tauri::command]
pub fn get_restore_result(
    state: State<'_, AppState>,
) -> Result<Option<RestoreResultDto>, String> {
    get_restore_result_of(&state)
}

/// 本次启动应用的恢复结果。
pub fn get_restore_result_of(state: &AppState) -> Result<Option<RestoreResultDto>, String> {
    Ok(
        vp_application::commands::backup::备份命令::本次恢复结果(state.恢复结果.as_ref()),
    )
}
