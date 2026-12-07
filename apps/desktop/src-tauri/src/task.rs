//! 任务命令：Tauri 适配层。
//!
//! 业务规则在 `vp_application::commands::task`（`docs/kernel.md` §9）。
//! 这一层只做三件事：取状态、装配依赖、转发。
//!
//! 每个命令分两层：带 `#[tauri::command]` 的薄壳只负责取状态，
//! 真正的逻辑在 `*_of(&AppState)` 里——后者可以被测试直接调用
//! （Tauri 的 `State` 没有公开构造方式）。

use tauri::State;
use vp_application::commands::task::{任务命令, 任务详情命令, 恢复命令};
use vp_domain::task::{Task, 任务命中};

use crate::execution::{人格运行时, 组装环境, 锁执行仓储};
use crate::AppState;

/// 三个 DTO 从命令层来——它们是前后端之间的词汇，改名要连着改契约。
pub use vp_application::commands::task::{RecoveryAction, RecoveryPlan, TaskDetail, 恢复结果};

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

    任务命令::new(&*仓储, &state.instance.person_id).列出任务(statuses)
}

/// 按技能查：这个技能跑过哪些任务。
///
/// 依据 `docs/kernel.md` §7.6：技能出现在任务的执行上下文里就算跑过。
#[tauri::command]
pub fn list_tasks_by_skill(
    state: State<'_, AppState>,
    skill_id: String,
) -> Result<Vec<任务命中>, String> {
    list_tasks_by_skill_of(&state, skill_id)
}

/// 按技能查：这个技能跑过哪些任务。
pub fn list_tasks_by_skill_of(
    state: &AppState,
    skill_id: String,
) -> Result<Vec<任务命中>, String> {
    let 仓储 = 锁任务仓储(state)?;

    任务命令::new(&*仓储, &state.instance.person_id).按技能查任务(skill_id)
}

/// 按工具查：这个工具出现在哪些任务里。
///
/// 依据 `docs/kernel.md` §7.6：执行上下文登记过，或者某一步真的调过它。
#[tauri::command]
pub fn list_tasks_by_tool(
    state: State<'_, AppState>,
    tool_id: String,
) -> Result<Vec<任务命中>, String> {
    list_tasks_by_tool_of(&state, tool_id)
}

/// 按工具查：这个工具出现在哪些任务里。
pub fn list_tasks_by_tool_of(
    state: &AppState,
    tool_id: String,
) -> Result<Vec<任务命中>, String> {
    let 仓储 = 锁任务仓储(state)?;

    任务命令::new(&*仓储, &state.instance.person_id).按工具查任务(tool_id)
}

/// 读出任务详情。
#[tauri::command]
pub fn get_task_detail(state: State<'_, AppState>, task_id: String) -> Result<TaskDetail, String> {
    get_task_detail_of(&state, task_id)
}

/// 读出任务详情。
pub fn get_task_detail_of(state: &AppState, task_id: String) -> Result<TaskDetail, String> {
    let 仓储 = 锁任务仓储(state)?;
    // 锁的顺序与执行仓储一致（任务在前、产物在后），两把锁不会互相等待。
    let 产物仓储 = state
        .artifacts
        .lock()
        .map_err(|_| "产物仓储不可用".to_string())?;

    任务详情命令::new(&*仓储, &*产物仓储).读出详情(task_id)
}

/// 暂停任务。
#[tauri::command]
pub fn pause_task(state: State<'_, AppState>, task_id: String) -> Result<Task, String> {
    pause_task_of(&state, task_id)
}

/// 暂停任务。
pub fn pause_task_of(state: &AppState, task_id: String) -> Result<Task, String> {
    let 仓储 = 锁任务仓储(state)?;

    任务命令::new(&*仓储, &state.instance.person_id).暂停任务(task_id)
}

/// 继续任务。
#[tauri::command]
pub fn resume_task(state: State<'_, AppState>, task_id: String) -> Result<Task, String> {
    resume_task_of(&state, task_id)
}

/// 继续任务。
pub fn resume_task_of(state: &AppState, task_id: String) -> Result<Task, String> {
    let 仓储 = 锁任务仓储(state)?;

    任务命令::new(&*仓储, &state.instance.person_id).继续任务(task_id)
}

/// 取消任务。
#[tauri::command]
pub fn cancel_task(state: State<'_, AppState>, task_id: String) -> Result<Task, String> {
    cancel_task_of(&state, task_id)
}

/// 取消任务。
pub fn cancel_task_of(state: &AppState, task_id: String) -> Result<Task, String> {
    let 仓储 = 锁任务仓储(state)?;

    任务命令::new(&*仓储, &state.instance.person_id).取消任务(task_id)
}

/// 重试任务。
#[tauri::command]
pub fn retry_task(state: State<'_, AppState>, task_id: String) -> Result<Task, String> {
    retry_task_of(&state, task_id)
}

/// 重试任务。
pub fn retry_task_of(state: &AppState, task_id: String) -> Result<Task, String> {
    let 仓储 = 锁任务仓储(state)?;

    任务命令::new(&*仓储, &state.instance.person_id).重试任务(task_id)
}

/// 删除任务记录。
///
/// 产物与消息只是解绑，不会被删掉（`docs/ui.md` §4.6.4）。
#[tauri::command]
pub fn delete_task(state: State<'_, AppState>, task_id: String) -> Result<(), String> {
    delete_task_of(&state, task_id)
}

/// 删除任务记录。
pub fn delete_task_of(state: &AppState, task_id: String) -> Result<(), String> {
    let 仓储 = 锁任务仓储(state)?;

    任务命令::new(&*仓储, &state.instance.person_id).删除任务记录(task_id)
}

/// 扫描未完成的任务，给出每个任务的恢复决策。
#[tauri::command]
pub fn recover_tasks(state: State<'_, AppState>) -> Result<Vec<RecoveryPlan>, String> {
    recover_tasks_of(&state)
}

/// 扫描未完成的任务，给出每个任务的恢复决策。
pub fn recover_tasks_of(state: &AppState) -> Result<Vec<RecoveryPlan>, String> {
    let 仓储 = 锁任务仓储(state)?;

    任务命令::new(&*仓储, &state.instance.person_id).扫描恢复()
}

/// 恢复一个任务：按步骤幂等性决定怎么恢复，然后接着跑。
///
/// 依据 `docs/kernel.md` §2.6.3：应用异常退出后要能识别没做完的任务；
/// 恢复时按任务步骤的幂等性决定是继续、重试还是要求人工处理，
/// 不能盲目重复执行所有步骤。
#[tauri::command]
pub fn recover_task(state: State<'_, AppState>, task_id: String) -> Result<恢复结果, String> {
    recover_task_of(&state, &task_id)
}

/// 恢复一个任务。
pub fn recover_task_of(state: &AppState, task_id: &str) -> Result<恢复结果, String> {
    // 恢复要接着跑任务，所以执行链上的仓储都得拿到。
    let 仓储 = 锁执行仓储(state)?;
    let 人格 = 人格运行时(&仓储);
    let 环境 = 组装环境(&仓储, &人格, state);

    恢复命令::new(
        &环境,
        &*仓储.skills,
        &*仓储.memory,
        &*仓储.settings,
        &*仓储.audits,
        &state.instance.person_id,
    )
    .挂上事件(&*state.events)
    .恢复任务(task_id.to_string())
}

/// 锁住任务仓储。
fn 锁任务仓储(
    state: &AppState,
) -> Result<std::sync::MutexGuard<'_, vp_storage::repository::OwnedTaskRepository>, String> {
    state.tasks.lock().map_err(|_| "任务仓储不可用".to_string())
}
