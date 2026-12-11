//! 任务恢复决策。
//!
//! 依据 `docs/kernel.md` §2.6.3：应用异常退出后要能识别未执行、执行中未完成、
//! 已完成、失败等待重试的任务；恢复时必须根据任务步骤的**幂等性**决定
//! 是继续、重试还是要求人工处理，不能盲目重复执行所有步骤。
//!
//! **对外提交是第五种情况**（`docs/kernel.md` §2.9.1）：带「外部提交」
//! 幂等键的步骤停在「执行中」，说明请求可能已经发出去了——结果未知。
//! 幂等键在这里不是重跑的通行证：外面的系统未必去重，自动重发可能
//! 同一篇发两遍。所以它不落进 `Retry`，单独落 `ExternalUnknown`，
//! 机器不动，先让人去外面的系统核实。
//!
//! **事件只负责通知，SQLite 中的任务状态才是恢复依据。**
//! 这里的输入只有任务主记录与它的步骤列表，不依赖任何通知通道。

use vp_domain::ports::{RepositoryError, TaskRepository};
use vp_domain::task::{StepStatus, Task, TaskStatus, TaskStep};

/// 恢复决策。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoveryDecision {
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

    /// 对外提交过，结果没记下来：机器不重发，先让人核实。
    ///
    /// 停在「执行中」的对外提交步骤——请求可能已经到外面的系统了。
    /// 这不是「失败」（失败意味着没发出去），也不是「可以重跑」
    /// （幂等键管不住外面的世界）。人得先去核实，确认没发出去才重发。
    ExternalUnknown {
        task_id: String,
        step_id: String,
        step_seq: i64,
        reason: String,
    },
}

/// 判断一个任务该怎么恢复。
///
/// 判据按「这一步做过什么」来定，不看任务停在哪一个状态：
///
/// - 已完成 → 结果留着，下一步继续（复用已有输出，不重跑）。
/// - 已跳过 → 下一步继续。
/// - 待执行 → 从这一步继续。
/// - 失败 → 重试这一步：失败意味着这一步没做完。
/// - 执行中 → 带对外提交键的结果未知，机器不重发；有普通幂等键才重试；
///   没有幂等键就要求人工处理，
///   因为重跑一个没有幂等保证的半途步骤可能造成重复副作用。
///
/// **只认没失效的行**（`docs/kernel.md` §2.6.2）：一条任务重跑过之后，
/// 同名的步骤有好几行，标成「已失效」的那些是上一次的事实——
/// 拿它们当现状，就是拿旧账当新账。
pub fn decide_recovery(task: &Task, steps: &[TaskStep]) -> RecoveryDecision {
    if !task.status.is_recoverable() {
        return RecoveryDecision::Finished;
    }

    // **当前行 = 没失效的行里尝试号最大的那行**。
    let 当前行: Vec<&TaskStep> = steps.iter().filter(|行| 行.是当前事实()).collect();

    // **锚行**：行号等于当前步骤的那一行。第一次跑时行号就是次序，
    // 重跑追加的行往后排——锚行说的是「当前那一步是哪一步」。
    let 锚 = steps.iter().find(|行| 行.seq == task.current_step);

    // **当前那一步的行全失效了 → 要人工处理**：输入换过了，
    // 结果没跟着重跑，机器不替人拍板（`docs/kernel.md` §2.6.3）。
    if let Some(锚) = 锚 {
        if 锚.status == StepStatus::Invalidated
            && !当前行.iter().any(|行| 行.name == 锚.name)
        {
            return RecoveryDecision::NeedsHuman {
                task_id: task.task_id.clone(),
                step_id: 锚.step_id.clone(),
                step_seq: 锚.seq,
                reason: "这一步的输入已经换过了（上一版不算数），要重跑它得先确认".into(),
            };
        }
    }

    let 当前步 = 当前行
        .iter()
        .find(|s| s.seq == task.current_step)
        .or_else(|| 当前行.iter().max_by_key(|s| (s.attempt, s.seq)));

    let Some(step) = 当前步 else {
        // 还没有任何步骤：从任务记录的当前步骤开始。
        return RecoveryDecision::Resume {
            task_id: task.task_id.clone(),
            next_step: task.current_step,
        };
    };

    match step.status {
        StepStatus::Completed | StepStatus::Skipped => RecoveryDecision::Resume {
            task_id: task.task_id.clone(),
            next_step: step.seq + 1,
        },
        StepStatus::Pending => RecoveryDecision::Resume {
            task_id: task.task_id.clone(),
            next_step: step.seq,
        },
        StepStatus::Failed => RecoveryDecision::Retry {
            task_id: task.task_id.clone(),
            step_id: step.step_id.clone(),
            step_seq: step.seq,
        },
        StepStatus::Running => {
            // **对外提交先于普通幂等键判**：带「外部提交」键的步骤
            // 停在执行中就是结果未知，哪怕它有键也不许自动重试——
            // 那个键记的是「尝试过」，不是「重跑安全」。
            if step.是对外提交() {
                RecoveryDecision::ExternalUnknown {
                    task_id: task.task_id.clone(),
                    step_id: step.step_id.clone(),
                    step_seq: step.seq,
                    reason: "这一步是对外提交，上次退出时没记下结果——请求可能已经发出去了。\
                             先去外面的系统核实（微信就去草稿箱看看），\
                             确认没发出去才重发；重发要重新确认。"
                        .into(),
                }
            } else if step.has_idempotency_key() {
                RecoveryDecision::Retry {
                    task_id: task.task_id.clone(),
                    step_id: step.step_id.clone(),
                    step_seq: step.seq,
                }
            } else {
                RecoveryDecision::NeedsHuman {
                    task_id: task.task_id.clone(),
                    step_id: step.step_id.clone(),
                    step_seq: step.seq,
                    reason: "这一步没有幂等键，自动重跑可能造成重复副作用".into(),
                }
            }
        }
        // **已失效的行不算做过**：输入换过了，它的结果说的是上一次的事。
        // 这一步要么重跑（有人点了重跑），要么等人拍板。
        StepStatus::Invalidated => RecoveryDecision::NeedsHuman {
            task_id: task.task_id.clone(),
            step_id: step.step_id.clone(),
            step_seq: step.seq,
            reason: "这一步的输入已经换过了（上一版不算数），要重跑它得先确认".into(),
        },
    }
}

/// 需要在启动时扫描恢复的状态。
pub fn recoverable_statuses() -> Vec<TaskStatus> {
    TaskStatus::all()
        .into_iter()
        .filter(|s| s.is_recoverable())
        .collect()
}

/// 扫描某个数字人的未完成任务，给出每个任务的恢复决策。
///
/// 只看任务主记录里的状态；已结束的任务不在结果里。
pub fn scan_recoverable(
    repo: &dyn TaskRepository,
    person_id: &str,
) -> Result<Vec<(Task, RecoveryDecision)>, RepositoryError> {
    let statuses = recoverable_statuses();
    let tasks = repo.list_tasks(person_id, &statuses)?;

    let mut 结果 = Vec::new();
    for task in tasks {
        let steps = repo.list_steps(&task.task_id)?;
        let decision = decide_recovery(&task, &steps);
        结果.push((task, decision));
    }
    Ok(结果)
}
