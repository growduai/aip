//! 多步骤执行。
//!
//! 依据 `kernel.md` §4.2 与 §2.6：智能体运行时负责理解任务、规划、
//! 工具调用、多步骤执行、上下文管理与任务恢复。
//!
//! 执行的每一步都立刻落库：任务状态、任务步骤、执行上下文快照都要能
//! 在应用异常退出后读回来（`kernel.md` §2.6.3）。

use std::collections::BTreeMap;

use chrono::Utc;
use vp_domain::artifact::KnowledgeClaimRef;
use vp_domain::ports::{RepositoryError, TaskRepository};
use vp_domain::task::{
    MemorySelection, SkillVersionRef, Task, TaskContextSnapshot, TaskStatus, TaskStep,
    ToolVersionRef,
};
use vp_persona_runtime::runtime::{PersonaError, PersonaRuntime};

use crate::plan::{Planner, TaskPlan};
use crate::prompt::system_prompt;
use crate::tools::{Tool, ToolContext, ToolError, ToolOutput};

/// 智能体运行时错误。
#[derive(Debug, thiserror::Error)]
pub enum AgentError {
    #[error("仓储操作失败：{0}")]
    Repository(#[from] RepositoryError),

    #[error("人格运行时错误：{0}")]
    Persona(#[from] PersonaError),

    #[error("工具错误：{0}")]
    Tool(#[from] ToolError),

    #[error("任务状态转移不合法：{0}")]
    Transition(#[from] vp_domain::task::TaskTransitionError),

    #[error("任务操作不合法：{0}")]
    Task(#[from] vp_domain::task::TaskError),

    #[error("步骤操作不合法：{0}")]
    Step(#[from] vp_domain::task::TaskStepError),

    #[error("计划不合法：{0}")]
    InvalidPlan(String),

    #[error("上下文快照不合法：{0}")]
    InvalidContext(#[from] vp_domain::task::TaskContextError),
}

/// 一次执行请求。
///
/// 这里的字段就是被冻结的执行上下文（`kernel.md` §2.3.3）：
/// 人格版本、知识快照、提示模板版本、模型供应方与标识都要带上。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionRequest {
    /// 任务属于哪个数字人。
    pub person_id: String,
    pub task_id: String,
    pub task_type: String,
    /// 用户请求。
    pub user_request: String,
    /// 人格发布版本。留空表示用当前生效的版本。
    pub persona_release_id: Option<String>,
    /// 知识快照。
    pub knowledge_snapshot_id: String,
    /// 提示模板版本。
    pub prompt_template_version: String,
    /// 模型供应方。
    pub provider_id: String,
    /// 模型标识。
    pub model_id: String,
    /// 模型版本。
    pub model_version: Option<String>,
    /// 模型参数。
    pub parameters: BTreeMap<String, String>,
    /// 实际使用的记忆。
    pub memory_selection: Vec<MemorySelection>,
    /// 知识范围：只检索这些分类的知识条目。空表示不限制。
    ///
    /// 依据 `ui.md` §4.6.3：用户能选知识范围。
    pub knowledge_scope: Vec<String>,
    /// 进入上下文的记忆正文。
    ///
    /// 执行上下文只记记忆的标识与版本（那是冻结的事实），
    /// 正文另走这一项——它是要给模型看的内容。
    pub memory_context: Vec<String>,
    /// 实际使用的技能版本。
    pub skill_versions: Vec<SkillVersionRef>,
    /// 实际使用的工具版本。
    pub tool_versions: Vec<ToolVersionRef>,
    /// 隐私策略版本。
    pub privacy_policy_version: String,
    /// 技能工作流给出的计划。
    ///
    /// 有就用它：技能说清楚了要调哪些工具、按什么顺序调。
    /// 没有就走规划器的模板。
    pub plan_override: Option<TaskPlan>,
}

/// 一次执行的结局。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionOutcome {
    /// 跑完的任务。
    pub task: Task,
    /// 跑过的步骤。
    pub steps: Vec<TaskStep>,
    /// 冻结的执行上下文。
    pub context: TaskContextSnapshot,
    /// 最后一步的输出。
    pub output: String,
    /// 全程引用到的知识条目。
    pub claim_refs: Vec<KnowledgeClaimRef>,
}

/// 智能体运行时。
///
/// 人格上下文只能经人格运行时拿到；数据只经仓储接口存取。
pub struct AgentRuntime<'a> {
    persona: &'a PersonaRuntime<'a>,
    tasks: &'a dyn TaskRepository,
    planner: &'a dyn Planner,
    tools: BTreeMap<String, Box<dyn Tool<'a> + 'a>>,
}

impl<'a> AgentRuntime<'a> {
    /// 组装智能体运行时。
    pub fn new(
        persona: &'a PersonaRuntime<'a>,
        tasks: &'a dyn TaskRepository,
        planner: &'a dyn Planner,
    ) -> Self {
        Self {
            persona,
            tasks,
            planner,
            tools: BTreeMap::new(),
        }
    }

    /// 装一个工具。同名工具会被替换。
    pub fn with_tool(mut self, tool: Box<dyn Tool<'a> + 'a>) -> Self {
        self.tools.insert(tool.name().to_string(), tool);
        self
    }

    /// 已装的工具名。
    pub fn tool_names(&self) -> Vec<String> {
        self.tools.keys().cloned().collect()
    }

    /// 执行一个任务。
    ///
    /// 任务记录在这里建出来：任务一建好就落库，
    /// 界面上立刻能看到它，不用等跑完才出现。
    pub fn execute(&self, request: ExecutionRequest) -> Result<ExecutionOutcome, AgentError> {
        let mut task = Task::new(
            request.person_id.clone(),
            request.task_id.clone(),
            request.task_type.clone(),
        )?;
        task.set_input(request.user_request.clone());
        self.tasks.save_task(&task)?;
        self.execute_existing(task, request)
    }

    /// 执行一个已经建好的任务。
    ///
    /// 任务必须处于 `created` 状态——那是新建任务的状态。
    pub fn execute_existing(
        &self,
        mut task: Task,
        request: ExecutionRequest,
    ) -> Result<ExecutionOutcome, AgentError> {
        if task.status != TaskStatus::Created {
            return Err(AgentError::InvalidPlan(format!(
                "任务当前是 {:?}，不是新建状态",
                task.status
            )));
        }

        // 校验：先确认这份计划能跑，再把任务推进到排队。
        task.transition_to(TaskStatus::Validating)?;
        self.tasks.save_task(&task)?;

        // 技能的工作流优先于默认计划：技能显式说了要调哪些工具。
        let plan = match &request.plan_override {
            Some(技能计划) if !技能计划.is_empty() => 技能计划.clone(),
            _ => self.planner.plan(&request.task_type, &request.user_request),
        };
        if plan.is_empty() {
            return Err(AgentError::InvalidPlan("计划里没有步骤".into()));
        }
        for step in &plan.steps {
            if !self.tools.contains_key(&step.tool) {
                return Err(AgentError::Tool(ToolError::NotFound(step.tool.clone())));
            }
        }

        task.transition_to(TaskStatus::Pending)?;
        self.tasks.save_task(&task)?;

        // 人格上下文：只能经人格运行时拿。
        let persona_context = match &request.persona_release_id {
            Some(release_id) => {
                self.persona
                    .load_release(release_id, &request.task_type)?
            }
            None => self.persona.load_active(&request.person_id, &request.task_type)?,
        };
        let 提示 = system_prompt(&persona_context);

        // 冻结执行上下文：跑之前定下来，后面不改。
        let snapshot = TaskContextSnapshot {
            task_id: request.task_id.clone(),
            persona_release_id: persona_context.persona_release_id.clone(),
            knowledge_snapshot_id: request.knowledge_snapshot_id.clone(),
            memory_selection: request.memory_selection.clone(),
            skill_versions: request.skill_versions.clone(),
            prompt_template_version: request.prompt_template_version.clone(),
            provider_id: request.provider_id.clone(),
            model_id: request.model_id.clone(),
            model_version: request.model_version.clone(),
            model_parameters: request.parameters.clone(),
            tool_versions: request.tool_versions.clone(),
            privacy_policy_version: request.privacy_policy_version.clone(),
            content_ir_id: None,
            created_at: Utc::now(),
        };
        snapshot.validate()?;
        self.tasks.save_context(&snapshot)?;

        task.transition_to(TaskStatus::Running)?;
        self.tasks.save_task(&task)?;

        let mut 步骤列表: Vec<TaskStep> = Vec::new();
        let mut 历史: Vec<String> = Vec::new();
        let mut 引用: Vec<KnowledgeClaimRef> = Vec::new();

        for (序号, plan_step) in plan.steps.iter().enumerate() {
            let 输入 = plan_step.resolve(&request.user_request, &历史.join("\n"), &提示);
            // 记忆正文跟着进这一步的输入：模型得看得见，
            // 才谈得上「用记忆说话」。
            let 输入 = if request.memory_context.is_empty() {
                输入
            } else {
                format!("{输入}\n\n【长期记忆】\n{}", request.memory_context.join("\n"))
            };
            let mut step = TaskStep::new(
                request.task_id.clone(),
                format!("{}-step-{序号}", request.task_id),
                序号 as i64,
                plan_step.name.clone(),
            )?;
            step.payload = Some(输入.clone());
            // 工具名也要记：沉淀技能时要从步骤里推出「这套做法」。
            step.tool = Some(plan_step.tool.clone());
            // 模板也要记：只记解析后的输入，沉淀技能时会把第一次的请求固化进去。
            step.input_template = Some(plan_step.input.clone());

            let tool = self
                .tools
                .get(&plan_step.tool)
                .expect("规划时已确认工具存在");

            // 有幂等键的步骤才能自动重跑。
            if let Some(键) = tool.idempotency_key(&输入) {
                step.set_idempotency_key(键);
            }
            self.tasks.save_step(&step)?;

            step.start()?;
            self.tasks.save_step(&step)?;

            let tool_context = ToolContext {
                request: &request,
                persona: &persona_context,
                history: &历史,
                claim_refs: &引用,
                system_prompt: &提示,
            };

            match tool.invoke(&输入, &tool_context) {
                Ok(ToolOutput { output, claim_refs }) => {
                    step.complete(output.clone())?;
                    self.tasks.save_step(&step)?;
                    历史.push(output);
                    引用.extend(claim_refs);
                }
                Err(e) => {
                    step.fail(e.to_string())?;
                    self.tasks.save_step(&step)?;
                    task.record_error(e.to_string());
                    task.transition_to(TaskStatus::Failed)?;
                    self.tasks.save_task(&task)?;
                    return Err(AgentError::Tool(e));
                }
            }

            task.set_current_step(序号 as i64)?;
            self.tasks.save_task(&task)?;
            步骤列表.push(step);
        }

        task.transition_to(TaskStatus::Completed)?;
        self.tasks.save_task(&task)?;

        Ok(ExecutionOutcome {
            output: 历史.last().cloned().unwrap_or_default(),
            task,
            steps: 步骤列表,
            context: snapshot,
            claim_refs: 引用,
        })
    }
}
