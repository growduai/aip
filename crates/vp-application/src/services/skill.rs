//! 技能服务：注册技能、挑技能、把技能的工作流交给运行时。
//!
//! 依据 V1.2 §13 清单第 10 项「Agent Runtime 与至少两个可用 Skill」
//! 与 `docs/kernel.md` §13.4：产物要能追溯实际使用的 Skill 版本。
//!
//! **挑法有章法**：技能的工作流写着它服务哪些任务类型，
//! 按任务类型挑技能就按这份声明来。挑不到就是没有——
//! 不硬塞一个，免得产物溯源里记下一个不相干的技能版本。

use vp_agent_runtime::plan::{SkillWorkflow, TaskPlan, WorkflowError};
use vp_domain::ports::{RepositoryError, SkillRepository};
use vp_domain::skill::{Skill, SkillVersion};
use vp_domain::task::SkillVersionRef;

/// 技能服务错误。
#[derive(Debug, thiserror::Error)]
pub enum SkillServiceError {
    /// 仓储操作失败。
    #[error("仓储操作失败：{0}")]
    Repository(#[from] RepositoryError),

    /// 技能工作流不合法。
    #[error("技能工作流不合法：{0}")]
    Workflow(#[from] WorkflowError),
}

/// 挑中的技能。
#[derive(Debug, Clone, PartialEq)]
pub struct SkillSelection {
    /// 技能标识。
    pub skill_id: String,
    /// 版本号。
    pub 版本: String,
    /// 执行上下文里用的版本引用。
    pub 引用: SkillVersionRef,
    /// 技能给出的计划。
    ///
    /// 工作流没写步骤就没有计划——这时走规划器的默认模板。
    pub 计划: Option<TaskPlan>,
}

/// 技能服务。
pub struct SkillService<'a> {
    skills: &'a dyn SkillRepository,
}

impl<'a> SkillService<'a> {
    /// 绑定技能仓储。
    pub fn new(skills: &'a dyn SkillRepository) -> Self {
        Self { skills }
    }

    /// 列出技能。`enabled_only` 为真时只列启用的。
    pub fn 技能列表(&self, enabled_only: bool) -> Result<Vec<Skill>, SkillServiceError> {
        Ok(self.skills.list_skills(enabled_only)?)
    }

    /// 列出某个技能的全部版本，按版本号从新到旧。
    pub fn 版本列表(&self, skill_id: &str) -> Result<Vec<SkillVersion>, SkillServiceError> {
        Ok(self.skills.list_versions(skill_id)?)
    }

    /// 保存技能。
    pub fn 保存技能(&self, skill: Skill) -> Result<Skill, SkillServiceError> {
        self.skills.save_skill(&skill)?;
        Ok(skill)
    }

    /// 启用或停用技能。
    ///
    /// 停用之后它不再被挑中，但版本仍留在库里——
    /// 历史任务要能复现，就不能让旧版本凭空消失。
    pub fn 切换技能(
        &self,
        skill_id: &str,
        enabled: bool,
    ) -> Result<Skill, SkillServiceError> {
        let mut skill = self
            .skills
            .load_skill(skill_id)?
            .ok_or_else(|| {
                SkillServiceError::Repository(RepositoryError::NotFound {
                    entity: "技能",
                    id: skill_id.to_string(),
                })
            })?;

        if enabled {
            skill.enable();
        } else {
            skill.disable();
        }
        self.skills.save_skill(&skill)?;
        Ok(skill)
    }

    /// 按任务类型挑技能。
    ///
    /// 选法：启用的技能逐个看它最新可用版本的工作流，
    /// 工作流说它服务这个任务类型，就选它。
    ///
    /// **同类任务里，最近动过的技能先用。**
    ///
    /// 列表是按创建时间排的（新建的在前），但**挑选用「最近动过的」**：
    /// 用户刚启用的那个技能就该立刻被挑中，而不是被更早创建的内置技能
    /// 压住——启用了却挑不中，等于没启用。
    ///
    /// 工作流坏了就报错——不能当成「这个技能不服务这个任务类型」，
    /// 那会把配置错误藏起来。
    /// 挑一个**指定的**技能。
    ///
    /// 用户明确点了哪个就用哪个，不再按任务类型猜。
    /// 停用的技能挑不到——停用了就是不用。
    pub fn 挑指定技能(&self, skill_id: &str) -> Result<Option<SkillSelection>, SkillServiceError> {
        let Some(skill) = self
            .skills
            .list_skills(true)?
            .into_iter()
            .find(|一项| 一项.skill_id == skill_id)
        else {
            return Ok(None);
        };
        let Some(version) = self.skills.latest_version(skill_id)? else {
            return Ok(None);
        };
        let Some(workflow) = version.workflow.as_deref() else {
            return Ok(None);
        };
        let 解析 = SkillWorkflow::parse(workflow)?;
        let 计划 = if 解析.steps.is_empty() {
            None
        } else {
            Some(TaskPlan::from_workflow(workflow)?)
        };
        Ok(Some(SkillSelection {
            skill_id: skill.skill_id.clone(),
            版本: version.version.clone(),
            引用: version.as_ref(),
            计划,
        }))
    }

    pub fn 挑技能(&self, task_type: &str) -> Result<Option<SkillSelection>, SkillServiceError> {
        // 候选里留「最近动过」的那一个。
        let mut 候选: Option<(Skill, SkillVersion)> = None;

        for skill in self.skills.list_skills(true)? {
            let Some(version) = self.skills.latest_version(&skill.skill_id)? else {
                continue;
            };
            let Some(workflow) = version.workflow.as_deref() else {
                continue;
            };

            let 解析 = SkillWorkflow::parse(workflow)?;
            if !解析.服务(task_type) {
                continue;
            }

            let 更新 = skill.updated_at;
            let 更近 = match &候选 {
                Some((已有, _)) => 更新 > 已有.updated_at,
                None => true,
            };
            if 更近 {
                候选 = Some((skill, version));
            }
        }

        let Some((skill, version)) = 候选 else {
            return Ok(None);
        };
        let Some(workflow) = version.workflow.as_deref() else {
            return Ok(None);
        };
        let 解析 = SkillWorkflow::parse(workflow)?;
        let 计划 = if 解析.steps.is_empty() {
            None
        } else {
            Some(TaskPlan::from_workflow(workflow)?)
        };

        Ok(Some(SkillSelection {
            skill_id: skill.skill_id.clone(),
            版本: version.version.clone(),
            引用: version.as_ref(),
            计划,
        }))
    }
}
