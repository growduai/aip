//! 工具注册表命令。
//!
//! 工具与技能同一套路：内置工具在首次启动时种下（幂等），之后用户可以
//! 改权限、停用某个工具——技能的工作流引用的工具得是注册表里有的。

use tauri::State;
use vp_domain::ports::ToolRepository;
use vp_domain::skill::tool::Tool;

use crate::AppState;

/// 列出注册表里的工具。
#[tauri::command]
pub fn list_tools(state: State<'_, AppState>) -> Result<Vec<Tool>, String> {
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
) -> Result<Tool, String> {
    toggle_tool_of(&state, &tool_id, enabled)
}

/// 启用或停用一个工具。
pub fn toggle_tool_of(state: &AppState, tool_id: &str, enabled: bool) -> Result<Tool, String> {
    let 仓储 = state.tools.lock().map_err(|_| "工具仓储不可用".to_string())?;
    let Some(mut 工具) = 仓储.load_tool(tool_id).map_err(to_string)? else {
        return Err(format!("注册表里没有这个工具：{tool_id}"));
    };
    工具.enabled = enabled;
    工具.updated_at = chrono::Utc::now();
    仓储.save_tool(&工具).map_err(to_string)?;
    Ok(工具)
}

/// 列出注册表里的工具。
pub fn list_tools_of(state: &AppState) -> Result<Vec<Tool>, String> {
    let 仓储 = state.tools.lock().map_err(|_| "工具仓储不可用".to_string())?;
    仓储.list_tools(false).map_err(to_string)
}

/// 把错误转成可读的消息。
fn to_string<E: std::fmt::Display>(错误: E) -> String {
    错误.to_string()
}
