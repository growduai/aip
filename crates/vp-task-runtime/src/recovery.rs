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
/// **并行分支下「当前那一步」不止一个**（`docs/kernel.md` §2.6.2）：
/// 没有依赖的两步可以同时跑，停下来的任务可能同时有几条分支没做完。
/// 所以决策看的是**全部当前行**，按安全优先排序——
/// 任一分支要人看，机器就不动这个任务；能自动动的才动。
///
/// **只认没失效的行**（`docs/kernel.md` §2.6.2）：一条任务重跑过之后，
/// 同名的步骤有好几行，标成「已失效」的那些是上一次的事实——
/// 拿它们当现状，就是拿旧账当新账。
pub fn decide_recovery(task: &Task, steps: &[TaskStep]) -> RecoveryDecision {
    if !task.status.is_recoverable() {
        return RecoveryDecision::Finished;
    }

    // **当前行 = 没失效的行里尝试号最大的那行**（每一步名字各算各的）。
    let 当前行: Vec<&TaskStep> = steps.iter().filter(|行| 行.是当前事实()).collect();

    // **哪一步的行全失效了 → 要人工处理**：输入换过了，结果没跟着重跑，
    // 机器不替人拍板（`docs/kernel.md` §2.6.3）。逐个名字看——
    // 只看一个「锚行」的话，并行分支下别的分支失效了它也看不见。
    let mut 名字们: Vec<&str> = Vec::new();
    for 行 in steps {
        if !名字们.contains(&行.name.as_str()) {
            名字们.push(行.name.as_str());
        }
    }
    for 名 in 名字们 {
        let 行们: Vec<&TaskStep> = steps.iter().filter(|行| 行.name == 名).collect();
        if !行们.is_empty() && 行们.iter().all(|行| 行.status == StepStatus::Invalidated) {
            return RecoveryDecision::NeedsHuman {
                task_id: task.task_id.clone(),
                step_id: 行们[0].step_id.clone(),
                step_seq: 行们[0].seq,
                reason: "这一步的输入已经换过了（上一版不算数），要重跑它得先确认".into(),
            };
        }
    }

    // **对外提交先于其余一切**：带「外部提交」键的步骤停在执行中就是
    // 结果未知——请求可能已经发出去了。哪怕别的分支都安全可续，
    // 机器也不许动这个任务，先让人去外面的系统核实。
    if let Some(step) = 当前行
        .iter()
        .find(|行| 行.status == StepStatus::Running && 行.是对外提交())
    {
        return RecoveryDecision::ExternalUnknown {
            task_id: task.task_id.clone(),
            step_id: step.step_id.clone(),
            step_seq: step.seq,
            reason: "这一步是对外提交，上次退出时没记下结果——请求可能已经发出去了。\
                     先去外面的系统核实（微信就去草稿箱看看），\
                     确认没发出去才重发；重发要重新确认。"
                .into(),
        };
    }

    // **没有幂等键的半途步骤 → 要人工处理**：重跑它可能造成重复副作用。
    if let Some(step) = 当前行
        .iter()
        .find(|行| 行.status == StepStatus::Running && !行.has_idempotency_key())
    {
        return RecoveryDecision::NeedsHuman {
            task_id: task.task_id.clone(),
            step_id: step.step_id.clone(),
            step_seq: step.seq,
            reason: "这一步没有幂等键，自动重跑可能造成重复副作用".into(),
        };
    }

    // **能自动重试的**：失败的那步（没做完），或带普通幂等键停在
    // 执行中的那步（键说「同样的输入，同样的效果」）。几条分支都可重试时
    // 取 seq 最小的，结论才不随扫描顺序漂。
    let 重试候选 = 当前行.iter().filter(|行| {
        行.status == StepStatus::Failed
            || (行.status == StepStatus::Running && 行.has_idempotency_key())
    });
    if let Some(step) = 重试候选.min_by_key(|行| 行.seq) {
        return RecoveryDecision::Retry {
            task_id: task.task_id.clone(),
            step_id: step.step_id.clone(),
            step_seq: step.seq,
        };
    }

    // **当前行都做完了**：结果留着，从最后一步之后接着跑。
    if !当前行.is_empty()
        && 当前行
            .iter()
            .all(|行| matches!(行.status, StepStatus::Completed | StepStatus::Skipped))
    {
        let 最靠后 = 当前行.iter().map(|行| 行.seq).max().unwrap_or(0);
        return RecoveryDecision::Resume {
            task_id: task.task_id.clone(),
            next_step: 最靠后 + 1,
        };
    }

    // **还有待执行的**：从最早的那个接着跑。并行分支下「接着跑」是
    // 调度器接着挑就绪的步骤，不是「第 N 步之后」（§2.6.2）。
    if let Some(step) = 当前行
        .iter()
        .filter(|行| 行.status == StepStatus::Pending)
        .min_by_key(|行| 行.seq)
    {
        return RecoveryDecision::Resume {
            task_id: task.task_id.clone(),
            next_step: step.seq,
        };
    }

    // 还没有任何步骤：从任务记录的当前步骤开始。
    RecoveryDecision::Resume {
        task_id: task.task_id.clone(),
        next_step: task.current_step,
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
