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

/// 内置技能。
///
/// 依据 V1.2 §13 清单第 10 项「Agent Runtime 与至少两个可用 Skill」：
/// 全新实例不能一个技能都没有——技能链路是 P3 的一部分，
/// 没有技能就没人能看见它怎么跑。
///
/// 工作流是**数据**：工具名由智能体运行时定义
/// （`vp_agent_runtime::plan`），这里写的是运行时认识的那套工具名。
/// 每个技能服务一类任务类型，不重叠——挑技能按工作流声明的服务类型
/// 逐个看，撞了就是说不清是谁的活。
const 内置技能: &[(&str, &str, &str, &str)] = &[
    (
        "knowledge-qa",
        "知识问答",
        "先检索本地知识库，再据检索结果回答；引用会带上来源。",
        r#"{"task_types": ["chat"], "steps": [{"name": "检索知识", "tool": "knowledge.search", "input": "{request}"}, {"name": "生成回答", "tool": "expression.generate", "input": "{request}\n{history}"}]}"#,
    ),
    (
        "tech-article",
        "技术文章写作",
        "先检索本地知识库，再写出带来源的技术文章。",
        r#"{"task_types": ["article"], "steps": [{"name": "检索知识", "tool": "knowledge.search", "input": "{request}"}, {"name": "生成正文", "tool": "expression.generate", "input": "{request}\n{history}"}]}"#,
    ),
    (
        "video-script",
        "视频脚本",
        "先检索本地知识库，再写出分镜与口播稿。",
        r#"{"task_types": ["script"], "steps": [{"name": "检索知识", "tool": "knowledge.search", "input": "{request}"}, {"name": "生成脚本", "tool": "expression.generate", "input": "{request}\n{history}"}]}"#,
    ),
    (
        "web-brief",
        "网页速览",
        "先把网页正文抓下来，再据它回答。",
        r#"{"task_types": ["web"], "steps": [{"name": "抓取网页", "tool": "web.fetch", "input": "{request}"}, {"name": "生成回答", "tool": "expression.generate", "input": "{request}\n{history}"}]}"#,
    ),
];

/// 种下内置技能。
///
/// **只在技能不存在时种**：用户改过的内置技能不能被下次启动覆盖回去。
/// 这是幂等的——重复启动不会重复建，也不会盖掉用户的改动。
pub fn 种下内置技能<R: SkillRepository>(仓储: &R) -> Result<(), String> {
    for (标识, 显示名, 说明, 工作流) in 内置技能 {
        if 仓储.load_skill(标识).map_err(to_string)?.is_some() {
            continue;
        }

        let 技能 = Skill::new(*标识, *显示名, *说明).map_err(to_string)?;
        仓储.save_skill(&技能).map_err(to_string)?;

        let mut 版本 = SkillVersion::new(format!("{标识}-v1.0.0"), *标识, "1.0.0")
            .map_err(to_string)?;
        版本.workflow = Some((*工作流).to_string());
        版本.enabled = true;
        仓储.save_version(&版本).map_err(to_string)?;
    }
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

    /// 运行时认识的工具名。
    ///
    /// 写死在这里，不从被测代码里 import：工具名改了要有人来改这里，
    /// 悄悄跟着变就等于没检查。
    const 已知工具: &[&str] = &["knowledge.search", "web.fetch", "expression.generate"];

    #[test]
    fn 内置技能至少两个() {
        assert!(
            内置技能.len() >= 2,
            "V1.2 §13 清单第 10 项要「至少两个可用 Skill」"
        );
    }

    #[test]
    fn 内置技能的工作流是合法的() {
        for (标识, _, _, 工作流) in 内置技能 {
            let 解析 = vp_agent_runtime::plan::SkillWorkflow::parse(工作流)
                .unwrap_or_else(|错误| panic!("{标识} 的工作流应当能解析：{错误}"));

            assert!(
                !解析.task_types.is_empty(),
                "{标识} 要写明服务哪些任务类型，否则挑技能挑不到它"
            );
            assert!(!解析.steps.is_empty(), "{标识} 要有步骤");
            for 步 in &解析.steps {
                assert!(
                    已知工具.contains(&步.tool.as_str()),
                    "{标识} 用了运行时没有的工具：{}",
                    步.tool
                );
            }
        }
    }

    #[test]
    fn 内置技能不抢同一个任务类型() {
        // 两个技能服务同一个任务类型时，挑技能只能挑到一个——
        // 说不清是谁的活，用户看到的执行上下文也会含糊。
        let mut 类型: Vec<String> = 内置技能
            .iter()
            .flat_map(|(_, _, _, 工作流)| {
                vp_agent_runtime::plan::SkillWorkflow::parse(工作流)
                    .expect("工作流应当能解析")
                    .task_types
            })
            .collect();
        类型.sort();
        let 原来 = 类型.len();
        类型.dedup();

        assert_eq!(类型.len(), 原来, "内置技能不能服务同一个任务类型");
    }
}
