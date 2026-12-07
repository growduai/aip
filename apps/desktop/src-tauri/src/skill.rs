//! 技能命令：Tauri 适配层。
//!
//! 业务规则在 `vp_application::commands::skill`（`docs/kernel.md` §9）。
//! 这一层只做三件事：取状态、装配依赖、转发。
//!
//! 每个命令分两层：带 `#[tauri::command]` 的薄壳只负责取状态，
//! 真正的逻辑在 `*_of(&AppState)` 里——后者可以被测试直接调用
//! （Tauri 的 `State` 没有公开构造方式）。

use tauri::State;
use vp_application::commands::skill::技能命令;
use vp_domain::skill::{Skill, SkillVersion};

use crate::AppState;

/// 技能视图与「种下内置技能」从命令层来——
/// 它们是前后端之间的词汇，业务规则也在那儿。
pub use vp_application::commands::skill::{SkillDto, 种下内置技能};

/// 列出技能。
#[tauri::command]
pub fn list_skills(state: State<'_, AppState>, enabled_only: bool) -> Result<Vec<SkillDto>, String> {
    list_skills_of(&state, enabled_only)
}

/// 列出技能。
pub fn list_skills_of(state: &AppState, enabled_only: bool) -> Result<Vec<SkillDto>, String> {
    let 仓储 = 锁技能仓储(state)?;
    技能命令::new(&*仓储)
        .列出技能(enabled_only)
        .map_err(to_string)
}

/// 保存一个技能。
#[tauri::command]
pub fn save_skill(state: State<'_, AppState>, skill: Skill) -> Result<Skill, String> {
    save_skill_of(&state, skill)
}

/// 保存一个技能。
pub fn save_skill_of(state: &AppState, skill: Skill) -> Result<Skill, String> {
    let 仓储 = 锁技能仓储(state)?;
    技能命令::new(&*仓储).保存技能(skill).map_err(to_string)
}

/// 保存一个技能版本。
#[tauri::command]
pub fn save_skill_version(
    state: State<'_, AppState>,
    version: SkillVersion,
) -> Result<SkillVersion, String> {
    save_skill_version_of(&state, version)
}

/// 保存一个技能版本。
pub fn save_skill_version_of(
    state: &AppState,
    version: SkillVersion,
) -> Result<SkillVersion, String> {
    let 仓储 = 锁技能仓储(state)?;
    技能命令::new(&*仓储).保存版本(version).map_err(to_string)
}

/// 启用或停用技能。
#[tauri::command]
pub fn toggle_skill(
    state: State<'_, AppState>,
    skill_id: String,
    enabled: bool,
) -> Result<Skill, String> {
    toggle_skill_of(&state, &skill_id, enabled)
}

/// 启用或停用技能。
pub fn toggle_skill_of(state: &AppState, skill_id: &str, enabled: bool) -> Result<Skill, String> {
    let 仓储 = 锁技能仓储(state)?;
    技能命令::new(&*仓储)
        .切换技能(skill_id, enabled)
        .map_err(to_string)
}

/// 列出某个技能的全部版本。
#[tauri::command]
pub fn list_skill_versions(
    state: State<'_, AppState>,
    skill_id: String,
) -> Result<Vec<SkillVersion>, String> {
    list_skill_versions_of(&state, &skill_id)
}

/// 列出某个技能的全部版本。
pub fn list_skill_versions_of(
    state: &AppState,
    skill_id: &str,
) -> Result<Vec<SkillVersion>, String> {
    let 仓储 = 锁技能仓储(state)?;
    技能命令::new(&*仓储).版本列表(skill_id).map_err(to_string)
}

/// 锁住技能仓储。
fn 锁技能仓储(
    state: &AppState,
) -> Result<std::sync::MutexGuard<'_, vp_storage::repository::OwnedSkillRepository>, String> {
    state
        .skills
        .lock()
        .map_err(|_| "技能仓储不可用".to_string())
}

/// 把编排层错误转成前端可读的字符串。
fn to_string<E: std::fmt::Display>(error: E) -> String {
    error.to_string()
}
