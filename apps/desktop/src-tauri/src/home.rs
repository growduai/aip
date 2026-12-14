//! 首页命令：Tauri 适配层。
//!
//! 汇总的规则在 `vp_application::commands::home`（`docs/kernel.md` §9）。
//! 这一层只做三件事：取状态、装配依赖、转发。

use tauri::State;

use crate::AppState;

/// 首页概览从命令层来——它就是前后端之间的词汇。
pub use vp_application::commands::home::{HomeActivityDto, HomeOverviewDto};

/// 读出首页概览。
#[tauri::command]
pub fn get_home_overview(state: State<'_, AppState>) -> Result<HomeOverviewDto, String> {
    get_home_overview_of(&state)
}

/// 读出首页概览。
pub fn get_home_overview_of(state: &AppState) -> Result<HomeOverviewDto, String> {
    let people = state.people.lock().map_err(|_| "数字人仓储不可用".to_string())?;
    let conversations = state
        .conversations
        .lock()
        .map_err(|_| "会话仓储不可用".to_string())?;
    let knowledge = state.knowledge.lock().map_err(|_| "知识仓储不可用".to_string())?;
    let artifacts = state.artifacts.lock().map_err(|_| "产物仓储不可用".to_string())?;
    let releases = state
        .releases
        .lock()
        .map_err(|_| "发布记录仓储不可用".to_string())?;
    let evaluations = state
        .evaluations
        .lock()
        .map_err(|_| "评测仓储不可用".to_string())?;
    let memory = state.memory.lock().map_err(|_| "记忆仓储不可用".to_string())?;

    vp_application::commands::home::首页命令::new(
        &*people,
        &*conversations,
        &*knowledge,
        &*artifacts,
        &*releases,
        &*evaluations,
        &*memory,
    )
    .读出概览(&state.instance.person_id)
}
