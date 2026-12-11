//! 多步骤执行。
//!
//! 依据 `docs/kernel.md` §4.2 与 §2.6：智能体运行时负责理解任务、规划、
//! 工具调用、多步骤执行、上下文管理与任务恢复。
//!
//! 执行的每一步都立刻落库：任务状态、任务步骤、执行上下文快照都要能
//! 在应用异常退出后读回来（`docs/kernel.md` §2.6.3）。

use std::collections::BTreeMap;

use chrono::Utc;
use vp_domain::artifact::KnowledgeClaimRef;
use vp_domain::events::{任务事件载荷, 任务进展事件, 事件名, 事件发布器};
use vp_domain::ports::{RepositoryError, TaskRepository};
use vp_domain::task::{
    MemorySelection, SkillVersionRef, StepStatus, Task, TaskContextSnapshot, TaskStatus, TaskStep,
    ToolVersionRef,
};
use vp_persona_runtime::anchor::ConsistencyViolation;
use vp_persona_runtime::runtime::{PersonaError, PersonaRuntime};
use vp_persona_runtime::context::PersonaRuntimeContext;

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

    #[error("产出违反人格约束：{0}")]
    Consistency(String),

    #[error("上下文快照不合法：{0}")]
    InvalidContext(#[from] vp_domain::task::TaskContextError),
}

/// 一次执行请求。
///
/// 这里的字段就是被冻结的执行上下文（`docs/kernel.md` §2.3.3）：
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
    /// 依据 `docs/ui.md` §4.6.3：用户能选知识范围。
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
    /// 内容中间层标识。
    ///
    /// 有共享内容中间层的任务（多模态表达）才填：
    /// 快照里记着它，这次产物的语义来源才说得清
    /// （`docs/kernel.md` §2.10、§7.3）。单体模态没有中间层，留空。
    pub content_ir_id: Option<String>,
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
    /// 事件发布口：任务跑到第几步了，界面得看得见
    /// （`docs/kernel.md` §9.2）。
    events: Option<&'a dyn 事件发布器>,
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
            events: None,
        }
    }

    /// 挂上事件发布口。
    pub fn with_events(mut self, events: &'a dyn 事件发布器) -> Self {
        self.events = Some(events);
        self
    }

    /// 发一条任务事件。
    ///
    /// 发不出去不算失败：任务状态已经落库了，
    /// 事件只是让界面快一步知道（`docs/kernel.md` §2.6.3）。
    fn 发(
        &self,
        名字: &'static str,
        task: &Task,
        step: Option<&str>,
        progress: Option<f64>,
        message: Option<&str>,
    ) {
        if let Some(events) = self.events {
            events.发布(&任务进展事件(
                名字,
                任务事件载荷::基础(
                    &task.task_id,
                    &task.person_id,
                    &task.task_type,
                    task.status.as_str(),
                )
                .带进展(step, progress, message),
            ));
        }
    }

    /// 查产出里有没有禁语。
    ///
    /// 人格一致性检查走人格运行时（`docs/kernel.md` §4.2）：
    /// 智能体运行时不能自己造一套人格定义来判合规。
    ///
    /// 返回 `None` 表示没有违规；返回 `Some` 是给人看的原因。
    fn 查禁语(&self, 人格: &PersonaRuntimeContext, 产出: &str) -> Option<String> {
        let 报告 = self.persona.检查产出(人格, 产出);
        if !报告.has_violation() {
            return None;
        }
        let 禁语: Vec<String> = 报告
            .violations
            .iter()
            .map(|违规| match 违规 {
                ConsistencyViolation::ForbiddenPhrase { phrase } => phrase.clone(),
            })
            .collect();
        Some(format!("产出出现禁语：{}", 禁语.join("、")))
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
    /// 新任务在 `created` 状态；恢复出来的任务在 `pending` 状态——
    /// 它已经校验过一遍了，接着往下跑就行，不必重新校验。
    pub fn execute_existing(
        &self,
        mut task: Task,
        request: ExecutionRequest,
    ) -> Result<ExecutionOutcome, AgentError> {
        let 恢复执行 = match task.status {
            TaskStatus::Created => false,
            TaskStatus::Pending => true,
            other => {
                return Err(AgentError::InvalidPlan(format!(
                    "任务当前是 {other:?}，不能执行（新建任务是 created，恢复的任务是 pending）"
                )));
            }
        };

        if !恢复执行 {
            // 校验：先确认这份计划能跑，再把任务推进到排队。
            task.transition_to(TaskStatus::Validating)?;
            self.tasks.save_task(&task)?;
        }

        // 技能的工作流优先于默认计划：技能显式说了要调哪些工具。
        let plan = match &request.plan_override {
            Some(技能计划) if !技能计划.is_empty() => 技能计划.clone(),
            _ => self.planner.plan(&request.task_type, &request.user_request),
        };
        // 校验不通过的任务是 `rejected`——终态，不再往下走
        // （`docs/kernel.md` §2.6.1）。停在 `validating` 不动的话，
        // 恢复扫描会一直把它当成没做完的任务。
        if plan.is_empty() {
            task.transition_to(TaskStatus::Rejected)?;
            self.tasks.save_task(&task)?;
            return Err(AgentError::InvalidPlan("计划里没有步骤".into()));
        }
        for step in &plan.steps {
            if !self.tools.contains_key(&step.tool) {
                task.transition_to(TaskStatus::Rejected)?;
                self.tasks.save_task(&task)?;
                return Err(AgentError::Tool(ToolError::NotFound(step.tool.clone())));
            }
        }

        if !恢复执行 {
            task.transition_to(TaskStatus::Pending)?;
            self.tasks.save_task(&task)?;
        }

        // 冻结执行上下文：跑之前定下来，后面不改（`docs/kernel.md` §7.3.1）。
        //
        // **恢复出来的任务沿用库里那一份**：人格可能已经发了新版、
        // 模型可能已经换了——这时把快照覆盖成新的，库里记的就成了
        // 「最后那次跑的时候环境是什么样」，而不是「这条任务是在什么
        // 条件下启动的」。所以先问库里有没有，有就按它跑。
        let (snapshot, persona_context) = match self.tasks.load_context(&request.task_id)? {
            Some(旧) => {
                let 人格 = self
                    .persona
                    .load_release(&旧.persona_release_id, &request.task_type)?;
                (旧, 人格)
            }
            None => {
                // 人格上下文：只能经人格运行时拿。
                let 人格 = match &request.persona_release_id {
                    Some(release_id) => {
                        self.persona
                            .load_release(release_id, &request.task_type)?
                    }
                    None => self.persona.load_active(&request.person_id, &request.task_type)?,
                };
                let snapshot = TaskContextSnapshot {
                    task_id: request.task_id.clone(),
                    persona_release_id: 人格.persona_release_id.clone(),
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
                    content_ir_id: request.content_ir_id.clone(),
                    engine_commits: Vec::new(),
                    identity_bundle_digest: None,
                    rewrite_reason: None,
                    plan_version: 0,
                    plan_digest: String::new(),
                    input_digest: String::new(),
                    created_at: Utc::now(),
                };
                snapshot.validate()?;
                self.tasks.save_context(&snapshot)?;
                (snapshot, 人格)
            }
        };
        let 提示 = system_prompt(&persona_context);

        task.transition_to(TaskStatus::Running)?;
        self.tasks.save_task(&task)?;
        self.发(事件名::任务已启动, &task, None, None, None);

        let mut 步骤列表: Vec<TaskStep> = Vec::new();
        let mut 历史: Vec<String> = Vec::new();
        let mut 引用: Vec<KnowledgeClaimRef> = Vec::new();

        // 恢复出来的任务带着上次的步骤记录：做过的步骤不重跑，
        // 没做完的接着做（`docs/kernel.md` §2.6.3）。
        let 旧步骤: Vec<TaskStep> = self.tasks.list_steps(&request.task_id).unwrap_or_default();

        for (序号, plan_step) in plan.steps.iter().enumerate() {
            // 已经做完的步骤：复用它的输出，接着往下走。
            if let Some(旧步) = 旧步骤
                .iter()
                .find(|步| 步.seq == 序号 as i64 && 步.status == StepStatus::Completed)
            {
                历史.push(旧步.output.clone().unwrap_or_default());
                步骤列表.push(旧步.clone());
                continue;
            }

            let 输入 = plan_step.resolve(&request.user_request, &历史.join("\n"), &提示);
            // 记忆正文跟着进这一步的输入：模型得看得见，
            // 才谈得上「用记忆说话」。
            let 输入 = if request.memory_context.is_empty() {
                输入
            } else {
                format!("{输入}\n\n【长期记忆】\n{}", request.memory_context.join("\n"))
            };
            // 上次留下的步骤记录接着用：步骤序号就是任务的进度，
            // 换一条新记录等于把进度说丢了。
            let mut step = match 旧步骤.iter().find(|步| 步.seq == 序号 as i64) {
                Some(旧步) => {
                    let mut 步 = 旧步.clone();
                    // 停在 running 或 failed 的步骤要重来一次。
                    步.reset()?;
                    步
                }
                None => {
                    let mut 步 = TaskStep::new(
                        request.task_id.clone(),
                        format!("{}-step-{序号}", request.task_id),
                        序号 as i64,
                        plan_step.name.clone(),
                    )?;
                    步.payload = Some(输入.clone());
                    // 工具名也要记：沉淀技能时要从步骤里推出「这套做法」。
                    步.tool = Some(plan_step.tool.clone());
                    // 模板也要记：只记解析后的输入，沉淀技能时会把第一次的那句请求固化进去。
                    步.input_template = Some(plan_step.input.clone());
                    步
                }
            };
            step.payload = Some(输入.clone());

            let tool = self
                .tools
                .get(&plan_step.tool)
                .expect("规划时已确认工具存在");

            // 报一下进展：长任务不能让人对着一个不动的界面等
            // （`docs/kernel.md` §9.2）。
            let 进度 = (序号 as f64 + 1.0) / (plan.steps.len().max(1) as f64);
            self.发(
                事件名::任务有进展,
                &task,
                Some(&plan_step.name),
                Some(进度),
                None,
            );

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
                    // 最后一步的产出就是要给人看的答案：它违反禁语就不算做完。
                    // 中间步骤不查——检索到的知识原文里可能就写着那些词，
                    // 拿它当违规是误判（`docs/kernel.md` §2.1.3 第 6 条）。
                    if 序号 + 1 == plan.steps.len() {
                        if let Some(原因) = self.查禁语(&persona_context, &output) {
                            // 这一步没做完：留着失败，任务才算失败。
                            // 标成「完成」再报违规，恢复扫描就找不到它了。
                            step.fail(原因.clone())?;
                            self.tasks.save_step(&step)?;
                            task.set_current_step(序号 as i64)?;
                            task.record_error(原因.clone());
                            task.transition_to(TaskStatus::Failed)?;
                            self.tasks.save_task(&task)?;
                            self.发(
                                事件名::任务已失败,
                                &task,
                                Some(&plan_step.name),
                                Some(进度),
                                Some(&原因),
                            );
                            return Err(AgentError::Consistency(原因));
                        }
                    }
                    step.complete(output.clone())?;
                    self.tasks.save_step(&step)?;
                    历史.push(output);
                    引用.extend(claim_refs);
                    self.发(
                        事件名::步骤已完成,
                        &task,
                        Some(&plan_step.name),
                        Some(进度),
                        None,
                    );
                }
                Err(e) => {
                    step.fail(e.to_string())?;
                    self.tasks.save_step(&step)?;
                    task.record_error(e.to_string());
                    // 等外部确认不是失败：任务停在「等工具」上，
                    // 东西到了再接着跑（`docs/kernel.md` §2.6.1 的 `waiting_tool`）。
                    let 下一步 = match &e {
                        ToolError::NeedsApproval { .. } => TaskStatus::WaitingTool,
                        _ => TaskStatus::Failed,
                    };
                    task.transition_to(下一步)?;
                    self.tasks.save_task(&task)?;
                    // 等外部确认与失败要说开：一个是「等东西回来」，
                    // 一个是「做砸了」，界面上的处置完全不同。
                    let 事件名 = if 下一步 == TaskStatus::WaitingTool {
                        事件名::任务在等工具
                    } else {
                        事件名::任务已失败
                    };
                    self.发(事件名, &task, Some(&plan_step.name), Some(进度), Some(&e.to_string()));
                    return Err(AgentError::Tool(e));
                }
            }

            task.set_current_step(序号 as i64)?;
            self.tasks.save_task(&task)?;
            步骤列表.push(step);
        }

        // 跑完先过一遍复核：产物与上下文齐备才算完
        // （`docs/kernel.md` §2.6.1 的 `reviewing`）。
        task.transition_to(TaskStatus::Reviewing)?;
        self.tasks.save_task(&task)?;
        self.发(事件名::任务在复核, &task, None, Some(1.0), None);

        let 最后一步 = 步骤列表.last();
        let 复核通过 = 最后一步
            .map(|步| !步.output.as_deref().unwrap_or_default().trim().is_empty())
            .unwrap_or(false);
        if !复核通过 {
            // 需要修订：回到运行中等着重跑，不判成失败
            // ——失败会让恢复扫描把它当成重试对象，而不是待办。
            task.transition_to(TaskStatus::Running)?;
            self.tasks.save_task(&task)?;
            self.发(
                事件名::任务有进展,
                &task,
                None,
                Some(1.0),
                Some("最后一步没有留下可复核的内容，任务回到运行中等着重跑"),
            );
            return Err(AgentError::InvalidPlan(
                "最后一步没有留下可复核的内容，任务回到运行中等着重跑".into(),
            ));
        }

        task.transition_to(TaskStatus::Completed)?;
        self.tasks.save_task(&task)?;
        self.发(事件名::任务已完成, &task, None, Some(1.0), None);

        Ok(ExecutionOutcome {
            output: 历史.last().cloned().unwrap_or_default(),
            task,
            steps: 步骤列表,
            context: snapshot,
            claim_refs: 引用,
        })
    }
}
