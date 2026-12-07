//! 创作编排服务。
//!
//! 依据 `docs/kernel.md` §5.2 与 `docs/ui.md` §4.6：创作工坊把数字人的人格与知识
//! 投影到具体表达形式，产物统一进 Artifacts，「我的作品」展示最近产物。

use vp_agent_runtime::ExecutionRequest;
use vp_domain::artifact::Artifact;
use vp_domain::events::{任务事件, 事件名};
use vp_domain::ports::{
    AuditRepository, MemoryRepository, RepositoryError, SettingsRepository, SkillRepository,
};
use vp_domain::task::{Task, TaskExecutionOptions};

use crate::services::chat::new_id;
use crate::services::env::{ExecutionEnv, 创作模板版本, 隐私策略版本};
use crate::services::settings::SettingsService;
use crate::services::tools::{生成工具, 浏览网页工具, 用户工具执行器};

/// 创作编排错误。
#[derive(Debug, thiserror::Error)]
pub enum StudioError {
    #[error("仓储操作失败：{0}")]
    Repository(#[from] RepositoryError),

    #[error("智能体运行时错误：{0}")]
    Agent(#[from] vp_agent_runtime::AgentError),

    #[error("找不到任务：{0}")]
    TaskNotFound(String),

    #[error("创作要求为空")]
    EmptyInput,

    #[error("技能服务错误：{0}")]
    Skill(#[from] crate::services::skill::SkillServiceError),

    #[error("记忆运行时错误：{0}")]
    Memory(#[from] vp_memory_runtime::MemoryError),

    #[error("执行上下文选项不合法：{0}")]
    InvalidOptions(String),

    #[error("找不到模型档案：{0}")]
    UnknownModelProfile(String),

    #[error("模型档案 {profile} 属于 {provider} 供应方，本机现在跑的是 {running}")]
    ModelProfileProviderMismatch {
        /// 档案标识。
        profile: String,
        /// 档案所属的供应方。
        provider: String,
        /// 本机实际在跑的供应方。
        running: String,
    },
}

/// 一次创作的结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudioOutcome {
    pub task: Task,
    /// 这一轮产出的产物。
    pub artifacts: Vec<Artifact>,
    /// 最终内容。
    pub output: String,
}

/// 一次最多带进上下文的记忆条数。
const 记忆条数: usize = 5;

/// 创作编排服务。
pub struct StudioService<'a> {
    env: &'a ExecutionEnv<'a>,
    /// 技能仓储。没挂上的话不挑技能，任务的技能版本就是空的。
    skills: Option<&'a dyn SkillRepository>,
    /// 记忆仓储。没挂上的话不检索记忆，执行上下文里的记忆选择就是空的。
    memory: Option<&'a dyn MemoryRepository>,
    /// 配置仓储。挂上之后，用户选的模型档案才认。
    settings: Option<&'a dyn SettingsRepository>,
    /// 审计仓储。挂上之后，执行通道的每次调用都留痕。
    audits: Option<&'a dyn AuditRepository>,
}

impl<'a> StudioService<'a> {
    pub fn new(env: &'a ExecutionEnv<'a>) -> Self {
        Self {
            env,
            skills: None,
            memory: None,
            settings: None,
            audits: None,
        }
    }

    /// 挂上审计仓储。
    ///
    /// 挂上之后，执行通道的每次调用（成了败了）都留一条 `audit_events`
    /// （`docs/kernel.md` §2.9.1）。
    pub fn with_audit(mut self, audits: &'a dyn AuditRepository) -> Self {
        self.audits = Some(audits);
        self
    }


    /// 挂上技能仓储。
    ///
    /// 挂上之后，任务会记下实际用的技能版本，
    /// 技能的工作流也会成为这次执行的计划。
    pub fn with_skills(mut self, skills: &'a dyn SkillRepository) -> Self {
        self.skills = Some(skills);
        self
    }

    /// 挂上记忆仓储。
    ///
    /// 挂上之后，这次创作会按创作要求检索长期记忆，
    /// 选中的记忆进执行上下文，正文也跟着进提示。
    pub fn with_memory(mut self, memory: &'a dyn MemoryRepository) -> Self {
        self.memory = Some(memory);
        self
    }

    /// 挂上配置仓储。
    ///
    /// 挂上之后，用户选定的模型档案才会被认。
    pub fn with_settings(mut self, settings: &'a dyn SettingsRepository) -> Self {
        self.settings = Some(settings);
        self
    }

    /// 建一个创作任务。任务先落库，界面上立刻能看到它。
    ///
    /// `options` 是用户选好的执行上下文（`docs/ui.md` §4.6.3）：
    /// 人格版本、知识范围、记忆范围、模型档案。
    /// 选项跟着任务走，隔一会儿才跑或者重试时用的还是同一份选择。
    pub fn create_task(
        &self,
        person_id: &str,
        task_type: &str,
        input: &str,
        options: Option<TaskExecutionOptions>,
    ) -> Result<Task, StudioError> {
        if input.trim().is_empty() {
            return Err(StudioError::EmptyInput);
        }
        if let Some(选项) = &options {
            选项.校验().map_err(|错误| StudioError::InvalidOptions(错误.to_string()))?;
        }

        let mut task = Task::new(person_id, new_id("t"), task_type)
            .map_err(|_| StudioError::EmptyInput)?;
        task.set_input(input);
        task.execution_options = options;
        self.env.tasks.save_task(&task)?;
        // 任务建好了就说一声：界面上立刻能看到它，
        // 不用等跑完才出现（`docs/kernel.md` §9.2）。
        if let Some(events) = self.env.events {
            events.发布(&任务事件(
                事件名::任务已创建,
                &task.task_id,
                &task.person_id,
                &task.task_type,
                task.status.as_str(),
            ));
        }
        Ok(task)
    }

    /// 跑一个创作任务。
    pub fn run(&self, task_id: &str) -> Result<StudioOutcome, StudioError> {
        let task = self
            .env
            .tasks
            .load_task(task_id)?
            .ok_or_else(|| StudioError::TaskNotFound(task_id.to_string()))?;

        let input = task.input.clone().unwrap_or_default();
        if input.trim().is_empty() {
            return Err(StudioError::EmptyInput);
        }

        let request = self.build_request(&task, &input)?;
        let planner = self.env.planner();
        // 工具按注册表来：停用的工具不注册——「停用」得是真的停用。
        let mut runtime = vp_agent_runtime::AgentRuntime::new(self.env.persona, self.env.tasks, &planner);
        // 事件发布口挂上：创作任务是长活，界面得看得见它走到哪儿了
        // （`docs/kernel.md` §9.2）。
        if let Some(events) = self.env.events {
            runtime = runtime.with_events(events);
        }
        if self.env.工具可用(vp_domain::skill::tool::知识检索工具名) {
            runtime = runtime.with_tool(Box::new(self.env.知识检索工具()));
        }
        if self.env.工具可用(vp_domain::skill::tool::生成工具名) {
            runtime = runtime.with_tool(Box::new(浏览网页工具(
                self.env.tools,
                self.skills,
                self.audits,
            )));
            runtime = runtime.with_tool(Box::new(生成工具::new(
                self.env.text_provider,
                self.env.artifacts,
                &self.env.assets_dir,
            )));
        }
        // **用户自己加的工具也注册进来**：它们是执行通道，
        // 一样过五道闸（`docs/kernel.md` §2.9.1）。
        for 工具 in self.env.用户工具() {
            runtime = runtime.with_tool(Box::new(用户工具执行器(
                vp_executor_runtime::user::用户工具通道::new(&工具),
                self.env.tools,
                self.skills,
                self.audits,
            )));
        }

        let 结局 = runtime.execute_existing(task, request)?;

        let artifacts = self.env.artifacts.list_artifacts(
            结局.task.person_id.as_str(),
            Some(结局.task.task_id.as_str()),
        )?;

        Ok(StudioOutcome {
            task: 结局.task,
            artifacts,
            output: 结局.output,
        })
    }

    /// 列出某个数字人的产物，按创建时间倒序。
    pub fn artifacts(&self, person_id: &str) -> Result<Vec<Artifact>, StudioError> {
        Ok(self.env.artifacts.list_artifacts(person_id, None)?)
    }

    /// 读出某个产物的溯源。
    pub fn provenance(
        &self,
        artifact_id: &str,
    ) -> Result<Option<vp_domain::artifact::Provenance>, StudioError> {
        Ok(self.env.artifacts.load_provenance(artifact_id)?)
    }

    /// 造一份执行请求。
    fn build_request(
        &self,
        task: &Task,
        input: &str,
    ) -> Result<ExecutionRequest, StudioError> {
        let capability = self.env.capability();
        let knowledge_snapshot_id = self
            .env
            .freeze_knowledge_snapshot(&task.person_id, &new_id("ks"))?;

        // 用户选好的执行上下文（`docs/ui.md` §4.6.3）：跟着任务走，重试时还是同一份。
        let 选项 = task.execution_options.clone();

        // 检索记忆：按创作要求找相关的长期记忆，范围由用户选的记忆类型定。
        let 记忆 = match self.memory {
            Some(仓储) => {
                let 运行时 = vp_memory_runtime::runtime::MemoryRuntime::new(仓储);
                let 类型 = 选项
                    .as_ref()
                    .map(|选项| 选项.memory_scope.clone())
                    .unwrap_or_default();
                运行时.retrieve(&task.person_id, input, &类型, 记忆条数)?
            }
            None => Vec::new(),
        };

        // 挑技能：工作流说它服务这个任务类型，就用它。
        // 挑不到就不填——执行上下文里的技能版本该是空的。
        let 技能 = match self.skills {
            Some(仓储) => {
                crate::services::skill::SkillService::new(仓储).挑技能(&task.task_type)?
            }
            None => None,
        };

        // 模型档案：只认跟实际供应方同一家。
        // 挑了别家的档案却让本机的 mock 供应方来生成，
        // 溯源里的「用了哪个模型」就成了假话。
        let mut model_id = capability.model_id.clone();
        let mut model_version = capability.model_version.clone();
        let mut parameters = std::collections::BTreeMap::new();
        if let Some(档案标识) = 选项.as_ref().and_then(|选项| 选项.model_profile_id.clone()) {
            let 档案 = match self.settings {
                Some(仓储) => SettingsService::new(仓储)
                    .模型档案(&档案标识)
                    .map_err(|_| StudioError::UnknownModelProfile(档案标识.clone()))?
                    .ok_or_else(|| StudioError::UnknownModelProfile(档案标识.clone()))?,
                None => return Err(StudioError::UnknownModelProfile(档案标识.clone())),
            };

            if 档案.provider_id != capability.provider_id {
                return Err(StudioError::ModelProfileProviderMismatch {
                    profile: 档案标识,
                    provider: 档案.provider_id,
                    running: capability.provider_id.clone(),
                });
            }
            model_id = 档案.model_id.clone();
            model_version = 档案.model_version.clone();
            if let Some(温度) = 档案.temperature {
                parameters.insert("temperature".to_string(), 温度.to_string());
            }
            if let Some(窗口) = 档案.context_window {
                parameters.insert("context_window".to_string(), 窗口.to_string());
            }
            if let Some(超时) = 档案.timeout_ms {
                parameters.insert("timeout_ms".to_string(), 超时.to_string());
            }
        }

        // 这次执行用到的工具与版本：填进执行上下文。
        let 计划 = 技能
            .as_ref()
            .and_then(|选中| 选中.计划.clone())
            .unwrap_or_else(|| self.env.planner().template_of(&task.task_type).clone());
        let tool_versions = self.env.工具版本(&计划);

        Ok(ExecutionRequest {
            person_id: task.person_id.clone(),
            task_id: task.task_id.clone(),
            task_type: task.task_type.clone(),
            user_request: input.to_string(),
            persona_release_id: 选项
                .as_ref()
                .and_then(|选项| 选项.persona_release_id.clone()),
            knowledge_snapshot_id,
            prompt_template_version: 创作模板版本.to_string(),
            provider_id: capability.provider_id,
            model_id,
            model_version,
            parameters,
            memory_selection: 记忆
                .iter()
                .map(|条目| vp_domain::task::MemorySelection {
                    memory_id: 条目.memory_id.clone(),
                    version: 条目.version as i64,
                })
                .collect(),
            memory_context: 记忆.iter().map(|条目| 条目.content.clone()).collect(),
            knowledge_scope: 选项
                .as_ref()
                .map(|选项| 选项.knowledge_scope.clone())
                .unwrap_or_default(),
            skill_versions: 技能
                .as_ref()
                .map(|选中| vec![选中.引用.clone()])
                .unwrap_or_default(),
            tool_versions,
            privacy_policy_version: 隐私策略版本.to_string(),
            // 创作任务走单体模态：产物没有共享的内容中间层。
            content_ir_id: None,
            plan_override: 技能.and_then(|选中| 选中.计划),
        })
    }
}
