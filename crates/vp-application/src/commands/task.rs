//! 任务命令：任务的查看与状态流转。
//!
//! 依据 `docs/ui.md` §4.6.4：任务列表要能查看详情、暂停、继续、取消、重试、
//! 删除任务记录；启动时还要能扫描出未完成的任务并给出恢复决策
//! （`docs/kernel.md` §2.6.3）。
//!
//! 业务规则在 `vp_application::services::task`；
//! 这一层只做两件事：装配依赖、把结果摆成前后端之间的词汇。
//!
//! DTO 的类型名与字段名一个字都不改——它们是前后端之间的契约
//! （`apps/desktop/contract/task.json`），改名要连着改契约。
//!
//! **命令按依赖拆开**：任务列表与状态流转只碰任务仓储，任务详情还要
//! 带上这个任务的产物——桌面壳那边锁一次仓储就是一次全局停顿
//! （`docs/kernel.md` §8.1 约束 3）。

use serde::Serialize;
use vp_domain::artifact::Artifact;
use vp_domain::events::{任务事件, 事件名, 事件发布器};
use vp_domain::ports::{
    ArtifactRepository, AuditRepository, MemoryRepository, SettingsRepository, SkillRepository,
    TaskRepository,
};
use vp_domain::task::{Task, TaskContextSnapshot, TaskStatus, TaskStep, 任务命中};
use vp_task_runtime::recovery::RecoveryDecision;

use crate::services::chat::ChatService;
use crate::services::env::ExecutionEnv;
use crate::services::studio::StudioService;
use crate::services::task::{RecoveryPlan as 服务恢复计划, TaskService};
use crate::workflows::recovery::恢复工作流;

/// 任务详情。
#[derive(Debug, Clone, Serialize)]
pub struct TaskDetail {
    /// 任务主记录。
    pub task: Task,
    /// 任务步骤，按步骤序号排列。
    pub steps: Vec<TaskStep>,
    /// 执行上下文快照：人格版本、模型、模板版本都在这里。
    pub context: Option<TaskContextSnapshot>,
    /// 这个任务产出的产物。
    pub artifacts: Vec<Artifact>,
}

/// 恢复决策。
///
/// 任务恢复的依据是 SQLite 里的状态，不是事件（`docs/kernel.md` §2.6.3）：
/// 这里把运行时的决策翻译成前端能直接照着做的动作。
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum RecoveryAction {
    /// 任务已经结束，不需要恢复。
    Finished,
    /// 从第几步继续执行。
    Resume {
        task_id: String,
        next_step: i64,
    },
    /// 重试某一步。
    Retry {
        task_id: String,
        step_id: String,
        step_seq: i64,
    },
    /// 需要人工处理：这一步不能自动重跑。
    NeedsHuman {
        task_id: String,
        step_id: String,
        step_seq: i64,
        reason: String,
    },
    /// 对外提交过、结果没记下来：先去外面的系统核实，别直接重发。
    ExternalUnknown {
        task_id: String,
        step_id: String,
        step_seq: i64,
        reason: String,
    },
}

/// 一个任务的恢复决策。
#[derive(Debug, Clone, Serialize)]
pub struct RecoveryPlan {
    /// 未完成的任务。
    pub task: Task,
    /// 该怎么恢复。
    pub action: RecoveryAction,
}

/// 任务命令：任务列表与状态流转。
///
/// 只拿任务仓储：这些事既不跑任务，也不碰产物。
pub struct 任务命令<'a> {
    tasks: &'a dyn TaskRepository,
    /// 当前数字人。
    person_id: String,
    /// 事件发布口：状态变了得说一声，界面上的任务卡片才跟得上
    /// （`docs/kernel.md` §9.2）。
    events: Option<&'a dyn 事件发布器>,
}

impl<'a> 任务命令<'a> {
    /// 造一个任务命令。
    pub fn new(tasks: &'a dyn TaskRepository, person_id: &str) -> Self {
        Self {
            tasks,
            person_id: person_id.to_string(),
            events: None,
        }
    }

    /// 挂上事件发布口。
    pub fn 挂上事件(mut self, events: &'a dyn 事件发布器) -> Self {
        self.events = Some(events);
        self
    }

    /// 发一条任务事件。
    ///
    /// 发不出去不算失败：任务状态已经落库了，
    /// 事件只是让界面快一步知道（`docs/kernel.md` §2.6.3）。
    fn 发(&self, 名字: &'static str, task: &Task) {
        if let Some(events) = self.events {
            events.发布(&任务事件(
                名字,
                &task.task_id,
                &task.person_id,
                &task.task_type,
                task.status.as_str(),
            ));
        }
    }

    /// 任务编排服务。
    fn service(&self) -> TaskService<'a> {
        TaskService::new(self.tasks)
    }

    /// 列出当前数字人的任务。
    ///
    /// 状态列表为空表示全部。
    pub fn 列出任务(&self, statuses: Option<Vec<String>>) -> Result<Vec<Task>, String> {
        let 状态 = 解析状态(statuses)?;

        self.service().list(&self.person_id, &状态).map_err(to_string)
    }

    /// 按技能查：这个技能跑过哪些任务。
    ///
    /// 依据 `docs/kernel.md` §7.6：技能出现在任务的执行上下文里，
    /// 就算它跑过这个任务。查不到就是没登记过——不编。
    pub fn 按技能查任务(&self, skill_id: String) -> Result<Vec<任务命中>, String> {
        self.service()
            .按技能查(&self.person_id, &skill_id)
            .map_err(to_string)
    }

    /// 按工具查：这个工具出现在哪些任务里。
    ///
    /// 依据 `docs/kernel.md` §7.6：执行上下文登记过（计划用它），
    /// 或者某一步真的调过它（真的调了它），两个来源都算。
    pub fn 按工具查任务(&self, tool_id: String) -> Result<Vec<任务命中>, String> {
        self.service()
            .按工具查(&self.person_id, &tool_id)
            .map_err(to_string)
    }

    /// 暂停任务。
    pub fn 暂停任务(&self, task_id: String) -> Result<Task, String> {
        let 任务 = self.service().pause(&task_id).map_err(to_string)?;
        self.发(事件名::任务已暂停, &任务);
        Ok(任务)
    }

    /// 继续任务。
    pub fn 继续任务(&self, task_id: String) -> Result<Task, String> {
        let 任务 = self.service().resume(&task_id).map_err(to_string)?;
        self.发(事件名::任务已恢复, &任务);
        Ok(任务)
    }

    /// 取消任务。
    pub fn 取消任务(&self, task_id: String) -> Result<Task, String> {
        let 任务 = self.service().cancel(&task_id).map_err(to_string)?;
        self.发(事件名::任务已取消, &任务);
        Ok(任务)
    }

    /// 重试任务。
    pub fn 重试任务(&self, task_id: String) -> Result<Task, String> {
        let 任务 = self.service().retry(&task_id).map_err(to_string)?;
        self.发(事件名::任务已恢复, &任务);
        Ok(任务)
    }

    /// 删除任务记录。
    ///
    /// 产物与消息只是解绑，不会被删掉（`docs/ui.md` §4.6.4）。
    pub fn 删除任务记录(&self, task_id: String) -> Result<(), String> {
        self.service().delete(&task_id).map_err(to_string)
    }

    /// 扫描未完成的任务，给出每个任务的恢复决策。
    pub fn 扫描恢复(&self) -> Result<Vec<RecoveryPlan>, String> {
        let 计划 = self.service().recover(&self.person_id).map_err(to_string)?;

        Ok(计划.into_iter().map(转成恢复计划).collect())
    }
}

/// 任务详情命令：任务详情要带上这个任务的产物。
///
/// 产物仓储另拿一份：只有详情这一件事要它。
pub struct 任务详情命令<'a> {
    tasks: &'a dyn TaskRepository,
    artifacts: &'a dyn ArtifactRepository,
}

impl<'a> 任务详情命令<'a> {
    /// 造一个任务详情命令。
    pub fn new(tasks: &'a dyn TaskRepository, artifacts: &'a dyn ArtifactRepository) -> Self {
        Self { tasks, artifacts }
    }

    /// 读出任务详情。
    ///
    /// 主记录、步骤、执行上下文与产物——界面上这一页要一次给齐。
    pub fn 读出详情(&self, task_id: String) -> Result<TaskDetail, String> {
        let 详情 = TaskService::new(self.tasks).detail(&task_id).map_err(to_string)?;

        // 产物按任务筛：详情页只列这个任务产出的那些。
        let 产物 = self
            .artifacts
            .list_artifacts(&详情.task.person_id, Some(&详情.task.task_id))
            .map_err(to_string)?;

        Ok(TaskDetail {
            task: 详情.task,
            steps: 详情.steps,
            context: 详情.context,
            artifacts: 产物,
        })
    }
}

/// 把编排层的恢复计划转成前端能照着做的动作。
fn 转成恢复计划(计划: 服务恢复计划) -> RecoveryPlan {
    RecoveryPlan {
        task: 计划.task,
        action: match 计划.decision {
            RecoveryDecision::Finished => RecoveryAction::Finished,
            RecoveryDecision::Resume {
                task_id,
                next_step,
            } => RecoveryAction::Resume {
                task_id,
                next_step,
            },
            RecoveryDecision::Retry {
                task_id,
                step_id,
                step_seq,
            } => RecoveryAction::Retry {
                task_id,
                step_id,
                step_seq,
            },
            RecoveryDecision::NeedsHuman {
                task_id,
                step_id,
                step_seq,
                reason,
            } => RecoveryAction::NeedsHuman {
                task_id,
                step_id,
                step_seq,
                reason,
            },
            RecoveryDecision::ExternalUnknown {
                task_id,
                step_id,
                step_seq,
                reason,
            } => RecoveryAction::ExternalUnknown {
                task_id,
                step_id,
                step_seq,
                reason,
            },
        },
    }
}

/// 解析前端传来的状态列表。
fn 解析状态(statuses: Option<Vec<String>>) -> Result<Vec<TaskStatus>, String> {
    let Some(statuses) = statuses else {
        return Ok(Vec::new());
    };
    statuses
        .iter()
        .map(|text| TaskStatus::parse(text).map_err(|e| e.to_string()))
        .collect()
}

/// 把编排层错误转成前端可读的字符串。
fn to_string<E: std::fmt::Display>(错误: E) -> String {
    错误.to_string()
}

/// 一次恢复的结果。
#[derive(Debug, Clone, Serialize)]
pub struct 恢复结果 {
    /// 任务标识。
    pub task_id: String,
    /// 恢复动作：resume / retry / needs_human / external_unknown / finished。
    pub action: String,
    /// 任务现在的状态。
    pub status: String,
    /// 要不要人工处理。
    ///
    /// 要的话机器就不动这个任务：替人拍板比不恢复更糟。
    pub needs_human: bool,
    /// 为什么（需要人工处理时才有）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// 恢复后从第几步接着跑。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_step: Option<i64>,
    /// 恢复后跑出来的正文（跑过了才有）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output: Option<String>,
}

/// 恢复命令：按步骤幂等性决定怎么恢复，然后接着跑。
///
/// 依据 `docs/kernel.md` §2.6.3：应用异常退出后要能识别没做完的任务；
/// 恢复时必须根据任务步骤的**幂等性**决定是继续、重试还是要求人工处理，
/// 不能盲目重复执行所有步骤。
///
/// 怎么判断在 `vp_task_runtime::recovery`；怎么把任务放回能接着跑的状态
/// 在 `workflows::recovery`；这里把两件事串起来，再把任务真的跑起来。
pub struct 恢复命令<'a> {
    env: &'a ExecutionEnv<'a>,
    /// 技能仓储：挑技能要用。
    skills: &'a dyn SkillRepository,
    /// 记忆仓储：检索长期记忆要用。
    memory: &'a dyn MemoryRepository,
    /// 配置仓储：模型档案要用。
    settings: &'a dyn SettingsRepository,
    /// 审计仓储：执行通道的每次调用都要留痕（`docs/kernel.md` §2.9.1）。
    audits: &'a dyn AuditRepository,
    /// 当前数字人。
    person_id: String,
    /// 事件发布口：恢复是后台动作，界面上得知道。
    events: Option<&'a dyn 事件发布器>,
}

impl<'a> 恢复命令<'a> {
    /// 造一个恢复命令。
    pub fn new(
        env: &'a ExecutionEnv<'a>,
        skills: &'a dyn SkillRepository,
        memory: &'a dyn MemoryRepository,
        settings: &'a dyn SettingsRepository,
        audits: &'a dyn AuditRepository,
        person_id: &str,
    ) -> Self {
        Self {
            env,
            skills,
            memory,
            settings,
            audits,
            person_id: person_id.to_string(),
            events: None,
        }
    }

    /// 挂上事件发布口。
    pub fn 挂上事件(mut self, events: &'a dyn 事件发布器) -> Self {
        self.events = Some(events);
        self
    }

    /// 恢复一个任务：决定怎么恢复 → 放回队列 → 接着跑。
    ///
    /// **需要人处理的任务不动**：机器替人拍板比不恢复更糟。
    pub fn 恢复任务(&self, task_id: String) -> Result<恢复结果, String> {
        let task = self
            .env
            .tasks
            .load_task(&task_id)
            .map_err(to_string)?
            .ok_or_else(|| format!("找不到任务：{task_id}"))?;

        // 别人的任务不碰：这个命令是给当前数字人恢复自己的活儿的。
        if task.person_id != self.person_id {
            return Err(format!("找不到任务：{task_id}"));
        }

        let mut 工作流 = 恢复工作流::new(self.env.tasks);
        if let Some(events) = self.events {
            工作流 = 工作流.挂上事件(events);
        }

        let 决定 = 工作流.执行(&task_id).map_err(to_string)?;

        let mut 结果 = 恢复结果 {
            task_id: task_id.clone(),
            action: 动作名(&决定.decision).to_string(),
            status: 决定.status.as_str().to_string(),
            needs_human: 决定.needs_human,
            reason: 决定.reason.clone(),
            next_step: 决定.next_step,
            output: None,
        };

        // 需要人处理或者已经结束的，就到这里：机器不动它。
        if 决定.needs_human || 决定.decision == RecoveryDecision::Finished {
            return Ok(结果);
        }

        // 接着跑。对话任务要挂回它原来那段对话，创作任务直接跑。
        let 输出 = match task.task_type.as_str() {
            "chat" => {
                let 服务 = ChatService::new(self.env)
                    .with_audit(self.audits)
                    .with_skills(self.skills)
                    .with_memory(self.memory);
                let 结局 = 服务.resume_task(&task_id).map_err(to_string)?;
                结局.assistant_message.content.clone()
            }
            _ => {
                let 服务 = StudioService::new(self.env)
                    .with_audit(self.audits)
                    .with_skills(self.skills)
                    .with_memory(self.memory)
                    .with_settings(self.settings);
                服务.run(&task_id).map_err(to_string)?.output
            }
        };

        结果.output = Some(输出);
        Ok(结果)
    }
}

/// 恢复动作的名字。
///
/// 前端按名字分派，名字变了就是契约变了。
fn 动作名(决定: &RecoveryDecision) -> &'static str {
    match 决定 {
        RecoveryDecision::Finished => "finished",
        RecoveryDecision::Resume { .. } => "resume",
        RecoveryDecision::Retry { .. } => "retry",
        RecoveryDecision::NeedsHuman { .. } => "needs_human",
        RecoveryDecision::ExternalUnknown { .. } => "external_unknown",
    }
}
