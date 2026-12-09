//! 任务恢复工作流：应用启动后把没做完的任务接着跑。
//!
//! 依据 `docs/kernel.md` §2.6.3：应用异常退出后要能识别尚未执行、
//! 正在执行但未完成、失败等待重试的任务；恢复时必须根据任务步骤的
//! **幂等性**决定是继续、重试还是要求人工处理，不能盲目重复执行所有步骤。
//!
//! **事件只负责通知，SQLite 中的任务状态才是恢复依据**
//! （`docs/kernel.md` §2.6.3）：这里读的是任务与步骤的记录，不依赖任何通知通道。
//!
//! 怎么判断（决策）在 `vp_task_runtime::recovery`；怎么把任务放回
//! 能接着跑的状态（执行）在这里。

use vp_domain::ports::{RepositoryError, TaskRepository};
use vp_domain::task::{Task, TaskStatus, TaskStep};
use vp_task_runtime::lifecycle::TaskRuntime;
use vp_task_runtime::recovery::{decide_recovery, scan_recoverable, RecoveryDecision};

use crate::events::{事件名, 事件发布器, 任务事件};

/// 恢复工作流错误。
#[derive(Debug, thiserror::Error)]
pub enum 恢复错误 {
    /// 仓储操作失败。
    #[error("仓储操作失败：{0}")]
    仓储(#[from] RepositoryError),

    /// 找不到任务。
    #[error("找不到任务：{0}")]
    找不到任务(String),

    /// 状态转移不合法。
    #[error("状态转移不合法：{0}")]
    转移(#[from] vp_domain::task::TaskTransitionError),

    /// 任务运行时错误。
    #[error("任务运行时错误：{0}")]
    运行时(#[from] vp_task_runtime::TaskRuntimeError),

    /// 任务本身的操作不合法。
    #[error("任务操作不合法：{0}")]
    任务(#[from] vp_domain::task::TaskError),

    /// 步骤操作不合法。
    #[error("任务步骤操作不合法：{0}")]
    步骤(#[from] vp_domain::task::TaskStepError),
}

/// 一个任务的恢复结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct 恢复决定 {
    /// 任务标识。
    pub task_id: String,
    /// 判断结果。
    pub decision: RecoveryDecision,
    /// 任务现在的状态。
    pub status: TaskStatus,
    /// 要不要人工处理。
    ///
    /// 要的话，任务**停在原地**：机器不该替人做这个决定。
    pub needs_human: bool,
    /// 为什么。
    pub reason: Option<String>,
    /// 恢复后从第几步接着跑。
    pub next_step: Option<i64>,
}

/// 任务恢复工作流。
pub struct 恢复工作流<'a> {
    tasks: &'a dyn TaskRepository,
    /// 事件发布口：恢复是后台动作，界面上得知道。
    events: Option<&'a dyn 事件发布器>,
}

impl<'a> 恢复工作流<'a> {
    /// 绑定任务仓储。
    pub fn new(tasks: &'a dyn TaskRepository) -> Self {
        Self { tasks, events: None }
    }

    /// 挂上事件发布口。
    pub fn 挂上事件(mut self, events: &'a dyn 事件发布器) -> Self {
        self.events = Some(events);
        self
    }

    /// 扫描未完成的任务，给出每个任务的恢复决定。
    ///
    /// 只读：不动任务。界面上先让人看见「有哪些任务要恢复」，
    /// 再决定要不要真的恢复。
    pub fn 扫描(&self, person_id: &str) -> Result<Vec<恢复决定>, 恢复错误> {
        let 扫描结果 = scan_recoverable(self.tasks, person_id)?;
        let mut 决定列表 = Vec::with_capacity(扫描结果.len());
        for (task, decision) in 扫描结果 {
            决定列表.push(恢复决定 {
                task_id: task.task_id.clone(),
                decision: decision.clone(),
                status: task.status,
                needs_human: false,
                reason: None,
                next_step: None,
            });
        }
        Ok(决定列表)
    }

    /// 执行一个任务的恢复：把任务放回能接着跑的状态。
    ///
    /// **需要人处理的任务不动**：机器替人拍板比不恢复更糟。
    pub fn 执行(&self, task_id: &str) -> Result<恢复决定, 恢复错误> {
        let mut task = self
            .tasks
            .load_task(task_id)?
            .ok_or_else(|| 恢复错误::找不到任务(task_id.to_string()))?;
        let steps = self.tasks.list_steps(task_id)?;
        let decision = decide_recovery(&task, &steps);

        match &decision {
            RecoveryDecision::Finished => Ok(恢复决定 {
                task_id: task_id.to_string(),
                decision: decision.clone(),
                status: task.status,
                needs_human: false,
                reason: None,
                next_step: None,
            }),

            RecoveryDecision::NeedsHuman { reason, .. } => Ok(恢复决定 {
                task_id: task_id.to_string(),
                decision: decision.clone(),
                status: task.status,
                needs_human: true,
                reason: Some(reason.clone()),
                next_step: None,
            }),

            // 对外提交的结果未知与「要人工处理」同路：机器都不动任务。
            // 区别只在原因——这里不是「不能重跑」，而是「可能已经发出去了」，
            // 人得先去外面的系统核实，确认没发出去才谈重发。
            RecoveryDecision::ExternalUnknown { reason, .. } => Ok(恢复决定 {
                task_id: task_id.to_string(),
                decision: decision.clone(),
                status: task.status,
                needs_human: true,
                reason: Some(reason.clone()),
                next_step: None,
            }),

            RecoveryDecision::Resume { next_step, .. } => {
                task.set_current_step(*next_step)?;
                self.排队(&mut task)?;
                self.发恢复事件(&task);
                Ok(恢复决定 {
                    task_id: task_id.to_string(),
                    decision: decision.clone(),
                    status: task.status,
                    needs_human: false,
                    reason: None,
                    next_step: Some(*next_step),
                })
            }

            RecoveryDecision::Retry { step_seq, .. } => {
                // 重试的那一步要退回待执行：它上次没做完。
                if let Some(step) = steps.iter().find(|步| 步.seq == *step_seq) {
                    let mut step = step.clone();
                    step.reset()?;
                    self.tasks.save_step(&step)?;
                }
                task.set_current_step(*step_seq)?;
                self.排队(&mut task)?;
                self.发恢复事件(&task);
                Ok(恢复决定 {
                    task_id: task_id.to_string(),
                    decision: decision.clone(),
                    status: task.status,
                    needs_human: false,
                    reason: None,
                    next_step: Some(*step_seq),
                })
            }
        }
    }

    /// 把任务放回排队状态。
    ///
    /// 走的是状态机允许的路：`running` 的任务得先暂停才能重排
    /// （`docs/kernel.md` §2.6.1 没有 `running → pending` 这条边）。
    fn 排队(&self, task: &mut Task) -> Result<(), 恢复错误> {
        let runtime = TaskRuntime::new(self.tasks);

        match task.status {
            TaskStatus::Pending => {}
            TaskStatus::Created => {
                runtime.开始校验(task)?;
                runtime.advance(task, TaskStatus::Pending)?;
            }
            TaskStatus::Validating => {
                runtime.advance(task, TaskStatus::Pending)?;
            }
            TaskStatus::Paused | TaskStatus::Failed => {
                runtime.advance(task, TaskStatus::Pending)?;
            }
            TaskStatus::Running => {
                runtime.pause(task)?;
                runtime.advance(task, TaskStatus::Pending)?;
            }
            TaskStatus::Reviewing => {
                // 复核没通过就是「需要修订」：回到运行，再排队。
                runtime.需要修订(task)?;
                runtime.pause(task)?;
                runtime.advance(task, TaskStatus::Pending)?;
            }
            other => {
                // `waiting_tool` 的任务在等外面的人或系统：
                // 机器替它重排，等于假装工具已经回来了。
                return Err(恢复错误::转移(
                    vp_domain::task::TaskTransitionError {
                        from: other,
                        to: TaskStatus::Pending,
                    },
                ));
            }
        }

        self.tasks.save_task(task)?;
        Ok(())
    }

    /// 说一声「这个任务被恢复了」。
    fn 发恢复事件(&self, task: &Task) {
        if let Some(events) = self.events {
            events.发布(&任务事件(
                事件名::任务已恢复,
                &task.task_id,
                &task.person_id,
                &task.task_type,
                task.status.as_str(),
            ));
        }
    }
}

/// 找出某一步。
///
/// 恢复重试时要按序号找步骤；找不到就是没有那一步。
pub fn 找步骤(steps: &[TaskStep], seq: i64) -> Option<&TaskStep> {
    steps.iter().find(|步| 步.seq == seq)
}
