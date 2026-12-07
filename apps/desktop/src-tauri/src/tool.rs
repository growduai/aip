//! 工具注册表命令：Tauri 适配层。
//!
//! 业务规则在 `vp_application::commands::tool`（`docs/kernel.md` §9）。

use tauri::State;
use vp_application::commands::tool::{UserToolDto, 工具命令};
use vp_application::services::tool::配额余量;
use vp_domain::skill::tool::ToolVersion;

use crate::AppState;

pub use vp_application::commands::tool::ToolDto;
pub use vp_application::services::tool::注册用户工具入参;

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

/// 设配额：窗口内最多调几次。
///
/// **限额与窗口要一起填**：只填一个说不清「多久调几次」。
/// 两个都空 = 不限。
#[tauri::command]
pub fn set_tool_quota(
    state: State<'_, AppState>,
    tool_id: String,
    quota_limit: Option<i64>,
    quota_window_seconds: Option<i64>,
) -> Result<ToolDto, String> {
    set_tool_quota_of(&state, &tool_id, quota_limit, quota_window_seconds)
}

/// 配额余量：窗口里已经发起过几次、还剩几次。
///
/// **数的是审计表里的真实记录**，不是界面上记的数。
#[tauri::command]
pub fn tool_quota_usage(state: State<'_, AppState>, tool_id: String) -> Result<配额余量, String> {
    tool_quota_usage_of(&state, &tool_id)
}

/// 注册一个用户自定义工具。
///
/// **密钥填引用**：`env:变量名`。密钥本身不进数据库、不进界面
/// （`AGENTS.md` §5.4）。
///
/// **入参收成一个结构体**：七个参数平铺传，漏一个、错一个都没有
/// 编译器提醒；收进结构体之后，漏填与错位都摆在明面上。
#[tauri::command]
pub fn register_user_tool(
    state: State<'_, AppState>,
    tool: 注册用户工具入参,
) -> Result<UserToolDto, String> {
    register_user_tool_of(&state, &tool)
}

/// 列出全部用户自定义工具。
#[tauri::command]
pub fn list_user_tools(state: State<'_, AppState>) -> Result<Vec<UserToolDto>, String> {
    list_user_tools_of(&state)
}

/// 读一个用户自定义工具。
#[tauri::command]
pub fn get_user_tool(state: State<'_, AppState>, tool_id: String) -> Result<UserToolDto, String> {
    get_user_tool_of(&state, &tool_id)
}

/// 删掉一个用户自定义工具。
#[tauri::command]
pub fn delete_user_tool(state: State<'_, AppState>, tool_id: String) -> Result<(), String> {
    delete_user_tool_of(&state, &tool_id)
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

/// 设配额。
pub fn set_tool_quota_of(
    state: &AppState,
    tool_id: &str,
    quota_limit: Option<i64>,
    quota_window_seconds: Option<i64>,
) -> Result<ToolDto, String> {
    let 仓储 = state.tools.lock().map_err(|_| "工具仓储不可用".to_string())?;
    工具命令::new(&*仓储)
        .设配额(tool_id, quota_limit, quota_window_seconds)
        .map_err(to_string)
}

/// 注册一个用户自定义工具。
pub fn register_user_tool_of(
    state: &AppState,
    入参: &注册用户工具入参,
) -> Result<UserToolDto, String> {
    let 仓储 = state.tools.lock().map_err(|_| "工具仓储不可用".to_string())?;
    let 用户工具 = state
        .user_tools
        .lock()
        .map_err(|_| "用户工具仓储不可用".to_string())?;
    工具命令::new(&*仓储)
        .with_user_tools(&*用户工具)
        .注册用户工具(入参)
        .map_err(to_string)
}

/// 列出全部用户自定义工具。
pub fn list_user_tools_of(state: &AppState) -> Result<Vec<UserToolDto>, String> {
    let 仓储 = state.tools.lock().map_err(|_| "工具仓储不可用".to_string())?;
    let 用户工具 = state
        .user_tools
        .lock()
        .map_err(|_| "用户工具仓储不可用".to_string())?;
    工具命令::new(&*仓储)
        .with_user_tools(&*用户工具)
        .用户工具列表()
        .map_err(to_string)
}

/// 读一个用户自定义工具。
pub fn get_user_tool_of(state: &AppState, tool_id: &str) -> Result<UserToolDto, String> {
    let 仓储 = state.tools.lock().map_err(|_| "工具仓储不可用".to_string())?;
    let 用户工具 = state
        .user_tools
        .lock()
        .map_err(|_| "用户工具仓储不可用".to_string())?;
    工具命令::new(&*仓储)
        .with_user_tools(&*用户工具)
        .用户工具详情(tool_id)
        .map_err(to_string)
}

/// 删掉一个用户自定义工具。
pub fn delete_user_tool_of(state: &AppState, tool_id: &str) -> Result<(), String> {
    let 仓储 = state.tools.lock().map_err(|_| "工具仓储不可用".to_string())?;
    let 用户工具 = state
        .user_tools
        .lock()
        .map_err(|_| "用户工具仓储不可用".to_string())?;
    工具命令::new(&*仓储)
        .with_user_tools(&*用户工具)
        .删除用户工具(tool_id)
        .map_err(to_string)
}

/// 配额余量。
pub fn tool_quota_usage_of(state: &AppState, tool_id: &str) -> Result<配额余量, String> {
    let 仓储 = state.tools.lock().map_err(|_| "工具仓储不可用".to_string())?;
    let 审计 = state.audits.lock().map_err(|_| "审计仓储不可用".to_string())?;
    工具命令::new(&*仓储)
        .with_audit(&*审计)
        .配额余量(tool_id, &state.instance.person_id)
        .map_err(to_string)
}

/// 把错误转成可读的消息。
fn to_string<E: std::fmt::Display>(错误: E) -> String {
    错误.to_string()
}
