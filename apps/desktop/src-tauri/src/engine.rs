//! 引擎命令：Tauri 适配层。
//!
//! 规则在 `vp_application::commands::engine`（`docs/kernel.md` §9、
//! §2.12「引擎的获取与体检」）。这一层只做三件事：取状态、装配依赖、转发。
//!
//! 每个命令分两层：带 `#[tauri::command]` 的薄壳只负责取状态，
//! 真正的逻辑在 `*_of(&AppState)` 里——后者可以被测试直接调用。

use tauri::State;
use vp_application::commands::engine::引擎命令;
use vp_application::services::engine::{引擎状态, 引擎配置, 系统环境, 体检报告};

use crate::AppState;

/// 读引擎配置。
#[tauri::command]
pub fn engine_get_config(state: State<'_, AppState>) -> Result<引擎配置, String> {
    engine_get_config_of(&state)
}

/// 读引擎配置。
pub fn engine_get_config_of(state: &AppState) -> Result<引擎配置, String> {
    let 仓储 = 锁配置仓储(state)?;
    引擎命令::new(&*仓储, &系统环境).读配置().map_err(to_string)
}

/// 存引擎配置。
#[tauri::command]
pub fn engine_save_config(
    state: State<'_, AppState>,
    config: 引擎配置,
) -> Result<引擎配置, String> {
    engine_save_config_of(&state, config)
}

/// 存引擎配置。
pub fn engine_save_config_of(state: &AppState, config: 引擎配置) -> Result<引擎配置, String> {
    let 仓储 = 锁配置仓储(state)?;
    引擎命令::new(&*仓储, &系统环境)
        .存配置(config)
        .map_err(to_string)
}

/// 读当前生效的引擎路径状态。
///
/// **界面配置优先，环境变量兜底**（`docs/kernel.md` §2.12）。
#[tauri::command]
pub fn engine_get_status(state: State<'_, AppState>) -> Result<引擎状态, String> {
    engine_get_status_of(&state)
}

/// 读当前生效的引擎路径状态。
pub fn engine_get_status_of(state: &AppState) -> Result<引擎状态, String> {
    let 仓储 = 锁配置仓储(state)?;
    引擎命令::new(&*仓储, &系统环境).状态().map_err(to_string)
}

/// 体检：解释器、依赖、三个仓、版本。
#[tauri::command]
pub fn engine_check(state: State<'_, AppState>) -> Result<体检报告, String> {
    engine_check_of(&state)
}

/// 体检：解释器、依赖、三个仓、版本。
pub fn engine_check_of(state: &AppState) -> Result<体检报告, String> {
    let 仓储 = 锁配置仓储(state)?;
    引擎命令::new(&*仓储, &系统环境).体检().map_err(to_string)
}

/// 锁住配置仓储。
fn 锁配置仓储(
    state: &AppState,
) -> Result<
    std::sync::MutexGuard<'_, vp_storage::repository::OwnedSettingsRepository>,
    String,
> {
    state
        .settings
        .lock()
        .map_err(|_| "配置仓储不可用".to_string())
}

/// 把编排层错误转成前端可读的字符串。
fn to_string<E: std::fmt::Display>(错误: E) -> String {
    错误.to_string()
}
