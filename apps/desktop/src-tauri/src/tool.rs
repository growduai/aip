//! 工具注册表命令：Tauri 适配层。
//!
//! 业务规则在 `vp_application::commands::tool`（`kernel.md` §9）。

use tauri::State;
use vp_application::commands::tool::工具命令;
use vp_domain::skill::tool::ToolVersion;

use crate::AppState;

pub use vp_application::commands::tool::ToolDto;

/// 列出注册表里的工具。
#[tauri::command]
pub fn list_tools(state: State<'_, AppState>) -> Result<Vec<ToolDto>, String> {
    list_tools_of(&state)
}

/// 启用或停用一个工具。
///
/// **停用是真的停用**：注册表里停用的工具不注册进运行时，
/// 技能的工作流也引用不了它。
#[tauri::command]
pub fn toggle_tool(
    state: State<'_, AppState>,
    tool_id: String,
    enabled: bool,
) -> Result<ToolDto, String> {
    toggle_tool_of(&state, &tool_id, enabled)
}

/// 列出某个工具的全部版本。
#[tauri::command]
pub fn list_tool_versions(
    state: State<'_, AppState>,
    tool_id: String,
) -> Result<Vec<ToolVersion>, String> {
    list_tool_versions_of(&state, &tool_id)
}

/// 启用或停用一个工具。
pub fn toggle_tool_of(state: &AppState, tool_id: &str, enabled: bool) -> Result<ToolDto, String> {
    let 仓储 = state.tools.lock().map_err(|_| "工具仓储不可用".to_string())?;
    工具命令::new(&*仓储)
        .切换工具(tool_id, enabled)
        .map_err(to_string)
}

/// 列出注册表里的工具。
pub fn list_tools_of(state: &AppState) -> Result<Vec<ToolDto>, String> {
    let 仓储 = state.tools.lock().map_err(|_| "工具仓储不可用".to_string())?;
    工具命令::new(&*仓储).列出工具().map_err(to_string)
}

/// 列出某个工具的全部版本。
pub fn list_tool_versions_of(state: &AppState, tool_id: &str) -> Result<Vec<ToolVersion>, String> {
    let 仓储 = state.tools.lock().map_err(|_| "工具仓储不可用".to_string())?;
    工具命令::new(&*仓储).版本列表(tool_id).map_err(to_string)
}

/// 把错误转成可读的消息。
fn to_string<E: std::fmt::Display>(错误: E) -> String {
    错误.to_string()
}
