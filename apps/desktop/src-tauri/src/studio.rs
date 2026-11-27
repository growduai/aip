//! 创作命令：把前端意图翻译成编排层调用。
//!
//! 依据 `ui.md` §4.6：创作工坊把数字人的人格与知识投影到具体表达形式，
//! 产物统一进 Artifacts，「我的作品」展示最近产物。
//!
//! 每个命令分两层：带 `#[tauri::command]` 的薄壳只负责取状态，
//! 真正的逻辑在 `*_of(&AppState)` 里——后者可以被测试直接调用
//! （Tauri 的 `State` 没有公开构造方式）。

use serde::Serialize;
use tauri::State;
use vp_application::services::studio::StudioService;
use vp_domain::artifact::{Artifact, Provenance};
use vp_domain::task::Task;

use crate::execution::{组装环境, 锁执行仓储, 人格运行时};
use crate::AppState;

/// 一次创作的结果。
#[derive(Debug, Clone, Serialize)]
pub struct StudioRun {
    /// 跑完的任务。
    pub task: Task,
    /// 这一轮产出的产物。
    pub artifacts: Vec<Artifact>,
    /// 最终内容。
    pub output: String,
}

/// 创建一个创作任务。
///
/// 任务先落库，界面上立刻能看到它；跑起来是另一次调用。
#[tauri::command]
pub fn create_studio_task(
    state: State<'_, AppState>,
    task_type: String,
    input: String,
) -> Result<Task, String> {
    create_studio_task_of(&state, task_type, input)
}

/// 创建一个创作任务。
pub fn create_studio_task_of(
    state: &AppState,
    task_type: String,
    input: String,
) -> Result<Task, String> {
    let 仓储 = 锁执行仓储(state)?;
    let 人格 = 人格运行时(&仓储);
    let 环境 = 组装环境(&仓储, &人格, state);
    let 服务 = StudioService::new(&环境);
    let person_id = state.instance.person_id.clone();

    服务
        .create_task(&person_id, &task_type, &input)
        .map_err(to_string)
}

/// 跑一个创作任务。
#[tauri::command]
pub fn run_studio_task(state: State<'_, AppState>, task_id: String) -> Result<StudioRun, String> {
    run_studio_task_of(&state, task_id)
}

/// 跑一个创作任务。
pub fn run_studio_task_of(state: &AppState, task_id: String) -> Result<StudioRun, String> {
    let 仓储 = 锁执行仓储(state)?;
    let 人格 = 人格运行时(&仓储);
    let 环境 = 组装环境(&仓储, &人格, state);
    let 服务 = StudioService::new(&环境);

    let 结局 = 服务.run(&task_id).map_err(to_string)?;

    Ok(StudioRun {
        task: 结局.task,
        artifacts: 结局.artifacts,
        output: 结局.output,
    })
}

/// 列出当前数字人的产物。
#[tauri::command]
pub fn list_artifacts(state: State<'_, AppState>) -> Result<Vec<Artifact>, String> {
    list_artifacts_of(&state)
}

/// 列出当前数字人的产物。
pub fn list_artifacts_of(state: &AppState) -> Result<Vec<Artifact>, String> {
    let 仓储 = 锁执行仓储(state)?;
    let 人格 = 人格运行时(&仓储);
    let 环境 = 组装环境(&仓储, &人格, state);
    let 服务 = StudioService::new(&环境);
    let person_id = state.instance.person_id.clone();

    服务.artifacts(&person_id).map_err(to_string)
}

/// 读出某个产物的溯源。
#[tauri::command]
pub fn get_artifact_provenance(
    state: State<'_, AppState>,
    artifact_id: String,
) -> Result<Option<Provenance>, String> {
    get_artifact_provenance_of(&state, artifact_id)
}

/// 读出某个产物的溯源。
pub fn get_artifact_provenance_of(
    state: &AppState,
    artifact_id: String,
) -> Result<Option<Provenance>, String> {
    let 仓储 = 锁执行仓储(state)?;
    let 人格 = 人格运行时(&仓储);
    let 环境 = 组装环境(&仓储, &人格, state);
    let 服务 = StudioService::new(&环境);

    服务.provenance(&artifact_id).map_err(to_string)
}

/// 把编排层错误转成前端可读的字符串。
fn to_string<E: std::fmt::Display>(error: E) -> String {
    error.to_string()
}
