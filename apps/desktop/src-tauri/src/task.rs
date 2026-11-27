//! 任务命令：把前端意图翻译成编排层调用。
//!
//! 依据 `ui.md` §4.6.4：任务列表要能查看详情、暂停、继续、取消、重试、
//! 删除任务记录；启动时还要能扫描出未完成的任务并给出恢复决策
//! （`kernel.md` §2.6.3）。
//!
//! 每个命令分两层：带 `#[tauri::command]` 的薄壳只负责取状态，
//! 真正的逻辑在 `*_of(&AppState)` 里——后者可以被测试直接调用
//! （Tauri 的 `State` 没有公开构造方式）。

use serde::Serialize;
use tauri::State;
use vp_application::services::task::{RecoveryPlan as 应用恢复计划, TaskService};
use vp_domain::artifact::Artifact;
use vp_domain::ports::ArtifactRepository;
use vp_domain::task::{Task, TaskContextSnapshot, TaskStatus, TaskStep};
use vp_task_runtime::recovery::RecoveryDecision;

use crate::AppState;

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
/// 任务恢复的依据是 SQLite 里的状态，不是事件（`kernel.md` §2.6.3）：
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
}

/// 一个任务的恢复决策。
#[derive(Debug, Clone, Serialize)]
pub struct RecoveryPlan {
    /// 未完成的任务。
    pub task: Task,
    /// 该怎么恢复。
    pub action: RecoveryAction,
}

/// 列出当前数字人的任务。
///
/// 状态列表为空表示全部。
#[tauri::command]
pub fn list_tasks(
    state: State<'_, AppState>,
    statuses: Option<Vec<String>>,
) -> Result<Vec<Task>, String> {
    list_tasks_of(&state, statuses)
}

/// 列出当前数字人的任务。
pub fn list_tasks_of(
    state: &AppState,
    statuses: Option<Vec<String>>,
) -> Result<Vec<Task>, String> {
    let 仓储 = 锁任务仓储(state)?;
    let 服务 = TaskService::new(&*仓储);
    let person_id = state.instance.person_id.clone();

    let 状态 = 解析状态(statuses)?;
    服务.list(&person_id, &状态).map_err(to_string)
}

/// 读出任务详情。
#[tauri::command]
pub fn get_task_detail(state: State<'_, AppState>, task_id: String) -> Result<TaskDetail, String> {
    get_task_detail_of(&state, task_id)
}

/// 读出任务详情。
pub fn get_task_detail_of(state: &AppState, task_id: String) -> Result<TaskDetail, String> {
    let 仓储 = 锁任务仓储(state)?;
    let 服务 = TaskService::new(&*仓储);

    let 详情 = 服务.detail(&task_id).map_err(to_string)?;

    let artifacts = state
        .artifacts
        .lock()
        .map_err(|_| "产物仓储不可用".to_string())?
        .list_artifacts(&详情.task.person_id, Some(&详情.task.task_id))
        .map_err(to_string)?;

    Ok(TaskDetail {
        task: 详情.task,
        steps: 详情.steps,
        context: 详情.context,
        artifacts,
    })
}

/// 暂停任务。
#[tauri::command]
pub fn pause_task(state: State<'_, AppState>, task_id: String) -> Result<Task, String> {
    pause_task_of(&state, task_id)
}

/// 暂停任务。
pub fn pause_task_of(state: &AppState, task_id: String) -> Result<Task, String> {
    let 仓储 = 锁任务仓储(state)?;
    let 服务 = TaskService::new(&*仓储);
    服务.pause(&task_id).map_err(to_string)
}

/// 继续任务。
#[tauri::command]
pub fn resume_task(state: State<'_, AppState>, task_id: String) -> Result<Task, String> {
    resume_task_of(&state, task_id)
}

/// 继续任务。
pub fn resume_task_of(state: &AppState, task_id: String) -> Result<Task, String> {
    let 仓储 = 锁任务仓储(state)?;
    let 服务 = TaskService::new(&*仓储);
    服务.resume(&task_id).map_err(to_string)
}

/// 取消任务。
#[tauri::command]
pub fn cancel_task(state: State<'_, AppState>, task_id: String) -> Result<Task, String> {
    cancel_task_of(&state, task_id)
}

/// 取消任务。
pub fn cancel_task_of(state: &AppState, task_id: String) -> Result<Task, String> {
    let 仓储 = 锁任务仓储(state)?;
    let 服务 = TaskService::new(&*仓储);
    服务.cancel(&task_id).map_err(to_string)
}

/// 重试任务。
#[tauri::command]
pub fn retry_task(state: State<'_, AppState>, task_id: String) -> Result<Task, String> {
    retry_task_of(&state, task_id)
}

/// 重试任务。
pub fn retry_task_of(state: &AppState, task_id: String) -> Result<Task, String> {
    let 仓储 = 锁任务仓储(state)?;
    let 服务 = TaskService::new(&*仓储);
    服务.retry(&task_id).map_err(to_string)
}

/// 删除任务记录。
///
/// 产物与消息只是解绑，不会被删掉（`ui.md` §4.6.4）。
#[tauri::command]
pub fn delete_task(state: State<'_, AppState>, task_id: String) -> Result<(), String> {
    delete_task_of(&state, task_id)
}

/// 删除任务记录。
pub fn delete_task_of(state: &AppState, task_id: String) -> Result<(), String> {
    let 仓储 = 锁任务仓储(state)?;
    let 服务 = TaskService::new(&*仓储);
    服务.delete(&task_id).map_err(to_string)
}

/// 扫描未完成的任务，给出每个任务的恢复决策。
#[tauri::command]
pub fn recover_tasks(state: State<'_, AppState>) -> Result<Vec<RecoveryPlan>, String> {
    recover_tasks_of(&state)
}

/// 扫描未完成的任务，给出每个任务的恢复决策。
pub fn recover_tasks_of(state: &AppState) -> Result<Vec<RecoveryPlan>, String> {
    let 仓储 = 锁任务仓储(state)?;
    let 服务 = TaskService::new(&*仓储);
    let person_id = state.instance.person_id.clone();

    let 计划 = 服务.recover(&person_id).map_err(to_string)?;
    Ok(计划.into_iter().map(转成恢复计划).collect())
}

/// 把编排层的恢复计划转成前端能照着做的动作。
fn 转成恢复计划(计划: 应用恢复计划) -> RecoveryPlan {
    RecoveryPlan {
        task: 计划.task,
        action: match 计划.decision {
            RecoveryDecision::Finished => RecoveryAction::Finished,
            RecoveryDecision::Resume { task_id, next_step } => {
                RecoveryAction::Resume { task_id, next_step }
            }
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

/// 锁住任务仓储。
fn 锁任务仓储(
    state: &AppState,
) -> Result<std::sync::MutexGuard<'_, vp_storage::repository::OwnedTaskRepository>, String> {
    state.tasks.lock().map_err(|_| "任务仓储不可用".to_string())
}

/// 把编排层错误转成前端可读的字符串。
fn to_string<E: std::fmt::Display>(error: E) -> String {
    error.to_string()
}
