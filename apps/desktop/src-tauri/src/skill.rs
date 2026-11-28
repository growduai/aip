//! 技能命令：注册、启停与版本查询。
//!
//! 依据 V1.2 §13 清单第 10 项「Agent Runtime 与至少两个可用 Skill」
//! 与 `ui.md` §4.8 的技能管理：技能列表与说明、输入输出契约、
//! 所需权限、已启用 / 已禁用、版本。
//!
//! 每个命令分两层：带 `#[tauri::command]` 的薄壳只负责取状态，
//! 真正的逻辑在 `*_of(&AppState)` 里。

use serde::Serialize;
use tauri::State;
use vp_application::services::skill::SkillService;
use vp_domain::ports::SkillRepository;
use vp_domain::skill::{Skill, SkillVersion};

use crate::AppState;

/// 供前端消费的技能视图。
///
/// 技能本身是领域结构（snake_case）；这里再包一层，
/// 把版本与「服务哪些任务类型」一起带出去——界面要一眼看见
/// 这个技能管什么事。
#[derive(Debug, Clone, Serialize)]
pub struct SkillDto {
    /// 技能标识。
    pub skill_id: String,
    /// 显示名。
    pub display_name: String,
    /// 说明。
    pub description: String,
    /// 输入契约（JSON Schema 文本）。
    pub input_schema: Option<String>,
    /// 输出契约（JSON Schema 文本）。
    pub output_schema: Option<String>,
    /// 所需权限。
    pub permissions: Option<String>,
    /// 启用没有。
    pub enabled: bool,
    /// 版本号列表，从新到旧。
    pub versions: Vec<String>,
    /// 这个技能服务哪些任务类型。
    pub task_types: Vec<String>,
}

/// 列出技能。
#[tauri::command]
pub fn list_skills(state: State<'_, AppState>, enabled_only: bool) -> Result<Vec<SkillDto>, String> {
    list_skills_of(&state, enabled_only)
}

/// 列出技能。
pub fn list_skills_of(state: &AppState, enabled_only: bool) -> Result<Vec<SkillDto>, String> {
    let 仓储 = 锁技能仓储(state)?;
    let 服务 = SkillService::new(&*仓储);

    let mut 结果 = Vec::new();
    for 技能 in 服务.技能列表(enabled_only).map_err(to_string)? {
        let 版本 = 服务.版本列表(&技能.skill_id).map_err(to_string)?;
        let 任务类型 = 版本
            .iter()
            .filter_map(|版本| 版本.workflow.as_deref())
            .filter_map(|工作流| vp_agent_runtime::plan::SkillWorkflow::parse(工作流).ok())
            .flat_map(|工作流| 工作流.task_types)
            .collect::<Vec<_>>();

        结果.push(SkillDto {
            skill_id: 技能.skill_id.clone(),
            display_name: 技能.display_name.clone(),
            description: 技能.description.clone(),
            input_schema: 技能.input_schema.clone(),
            output_schema: 技能.output_schema.clone(),
            permissions: 技能.permissions.clone(),
            enabled: 技能.enabled,
            versions: 版本.iter().map(|版本| 版本.version.clone()).collect(),
            task_types: 任务类型,
        });
    }

    Ok(结果)
}

/// 保存一个技能。
#[tauri::command]
pub fn save_skill(state: State<'_, AppState>, skill: Skill) -> Result<Skill, String> {
    save_skill_of(&state, skill)
}

/// 保存一个技能。
pub fn save_skill_of(state: &AppState, skill: Skill) -> Result<Skill, String> {
    let 仓储 = 锁技能仓储(state)?;
    let 服务 = SkillService::new(&*仓储);
    服务.保存技能(skill).map_err(to_string)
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
    仓储.save_version(&version).map_err(to_string)?;
    Ok(version)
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
pub fn toggle_skill_of(
    state: &AppState,
    skill_id: &str,
    enabled: bool,
) -> Result<Skill, String> {
    let 仓储 = 锁技能仓储(state)?;
    let 服务 = SkillService::new(&*仓储);
    服务.切换技能(skill_id, enabled).map_err(to_string)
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
    let 服务 = SkillService::new(&*仓储);
    服务.版本列表(skill_id).map_err(to_string)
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
