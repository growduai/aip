//! 工具注册表命令。
//!
//! 工具与技能同一套路：内置工具在首次启动时种下（幂等），之后用户可以
//! 改权限、停用某个工具——技能的工作流引用的工具得是注册表里有的。

use serde::Serialize;
use tauri::State;
use vp_application::services::tool::ToolService;
use vp_domain::skill::tool::{Tool, ToolVersion};

use crate::AppState;

/// 工具注册表里的一项。
///
/// **带版本号列表**：工具是数据，版本也是数据。界面上要能一眼看见
/// 「这个工具现在有哪几版」——版本藏起来，「停用是真的停用」这种承诺
/// 就没有着落（`kernel.md` §6.1）。
#[derive(Debug, Clone, Serialize)]
pub struct ToolDto {
    /// 工具标识。工作流里引用的就是它。
    pub tool_id: String,
    /// 显示名。
    pub display_name: String,
    /// 一句话说明。
    pub description: String,
    /// 这个工具要的权限（JSON 数组文本）。
    pub permissions: String,
    /// 能不能用。停用的工具不该被技能引用。
    pub enabled: bool,
    /// 版本号列表，从新到旧。
    pub versions: Vec<String>,
}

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
    let 服务 = ToolService::new(&*仓储);
    let 工具 = 服务.切换工具(tool_id, enabled).map_err(to_string)?;
    let 版本 = 服务.版本列表(tool_id).map_err(to_string)?;
    Ok(转成_dto(工具, 版本))
}

/// 列出注册表里的工具。
pub fn list_tools_of(state: &AppState) -> Result<Vec<ToolDto>, String> {
    let 仓储 = state.tools.lock().map_err(|_| "工具仓储不可用".to_string())?;
    let 服务 = ToolService::new(&*仓储);
    let 工具列表 = 服务.工具列表(false).map_err(to_string)?;

    let mut 结果 = Vec::new();
    for 工具 in 工具列表 {
        let 版本 = 服务.版本列表(&工具.tool_id).map_err(to_string)?;
        结果.push(转成_dto(工具, 版本));
    }
    Ok(结果)
}

/// 列出某个工具的全部版本。
pub fn list_tool_versions_of(state: &AppState, tool_id: &str) -> Result<Vec<ToolVersion>, String> {
    let 仓储 = state.tools.lock().map_err(|_| "工具仓储不可用".to_string())?;
    let 服务 = ToolService::new(&*仓储);
    服务.版本列表(tool_id).map_err(to_string)
}

/// 把工具与它的版本拼成界面要的那一项。
fn 转成_dto(工具: Tool, 版本: Vec<ToolVersion>) -> ToolDto {
    ToolDto {
        tool_id: 工具.tool_id,
        display_name: 工具.display_name,
        description: 工具.description,
        permissions: 工具.permissions,
        enabled: 工具.enabled,
        versions: 版本.into_iter().map(|版本| 版本.version).collect(),
    }
}

/// 把错误转成可读的消息。
fn to_string<E: std::fmt::Display>(错误: E) -> String {
    错误.to_string()
}
