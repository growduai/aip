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

/// 列出注册表里的工具。
pub fn list_tools_of(state: &AppState) -> Result<Vec<Tool>, String> {
    let 仓储 = state.tools.lock().map_err(|_| "工具仓储不可用".to_string())?;
    仓储.list_tools(false).map_err(to_string)
}

/// 把错误转成可读的消息。
fn to_string<E: std::fmt::Display>(错误: E) -> String {
    错误.to_string()
}
