//! 首次启动向导命令：Tauri 适配层。
//!
//! 规则在 `vp_application::commands::setup`（`docs/kernel.md` §9）。
//! 这一层只做三件事：取状态、装配依赖、转发。

use tauri::State;

use crate::AppState;

/// 向导状态从命令层来——它就是前后端之间的词汇。
pub use vp_application::commands::setup::SetupStatusDto;

/// 读向导状态。
#[tauri::command]
pub fn get_setup_status(state: State<'_, AppState>) -> Result<SetupStatusDto, String> {
    get_setup_status_of(&state)
}

/// 读向导状态。
pub fn get_setup_status_of(state: &AppState) -> Result<SetupStatusDto, String> {
    vp_application::commands::setup::向导命令::new(&state.setup).读状态()
}

/// 标记向导已完成。
#[tauri::command]
pub fn complete_setup(state: State<'_, AppState>) -> Result<(), String> {
    complete_setup_of(&state)
}

/// 标记向导已完成。
pub fn complete_setup_of(state: &AppState) -> Result<(), String> {
    vp_application::commands::setup::向导命令::new(&state.setup).标记完成()
}

/// 改数字人显示名。
///
/// 返回改完之后的向导状态：界面上一次就能拿到新名字，
/// 不用再问一遍。
#[tauri::command]
pub fn rename_person(
    state: State<'_, AppState>,
    display_name: String,
) -> Result<SetupStatusDto, String> {
    rename_person_of(&state, &display_name)
}

/// 改数字人显示名。
pub fn rename_person_of(state: &AppState, display_name: &str) -> Result<SetupStatusDto, String> {
    vp_application::commands::setup::向导命令::new(&state.setup).改显示名(display_name)
}
