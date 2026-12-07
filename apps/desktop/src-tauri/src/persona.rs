//! 人格命令：Tauri 适配层。
//!
//! 这一层只做三件事：取状态、装配依赖、转发。
//! 业务规则在 `vp_application::commands::persona`——前端不直接碰运行时，
//! 桌面壳也不重复实现一遍（`docs/kernel.md` §9）。
//!
//! 每个命令分两层：带 `#[tauri::command]` 的薄壳只负责取状态，
//! 真正的逻辑在 `*_of(&AppState)` 里——后者可以被测试直接调用
//! （Tauri 的 `State` 没有公开构造方式）。

use tauri::State;
use vp_application::commands::persona::人格命令;
use vp_domain::persona::{PersonaContract, PersonaRelease};
use vp_persona_runtime::FieldChange;
use vp_storage::repository::{OwnedPersonaRepository, OwnedTaskRepository};

use crate::AppState;

/// 人格详情从命令层来——它就是前后端之间的词汇。
pub use vp_application::commands::persona::PersonaDetail;

/// 读取当前人格。
#[tauri::command]
pub fn get_persona(state: State<'_, AppState>) -> Result<PersonaDetail, String> {
    get_persona_of(&state)
}

/// 读取当前人格。
pub fn get_persona_of(state: &AppState) -> Result<PersonaDetail, String> {
    let repos = lock(state)?;
    人格命令::new(&*repos.persona, &*repos.tasks, &state.instance.person_id)
        .挂上事件(&*state.events)
        .读取当前人格()
        .map_err(to_string)
}

/// 列出全部人格版本。
#[tauri::command]
pub fn list_persona_versions(state: State<'_, AppState>) -> Result<Vec<PersonaRelease>, String> {
    list_persona_versions_of(&state)
}

/// 列出全部人格版本。
pub fn list_persona_versions_of(state: &AppState) -> Result<Vec<PersonaRelease>, String> {
    let repos = lock(state)?;
    人格命令::new(&*repos.persona, &*repos.tasks, &state.instance.person_id)
        .挂上事件(&*state.events)
        .列出全部版本()
        .map_err(to_string)
}

/// 保存人格草稿。
///
/// 草稿不影响当前生效版本。
#[tauri::command]
pub fn save_persona_draft(
    state: State<'_, AppState>,
    contract: PersonaContract,
) -> Result<PersonaRelease, String> {
    save_persona_draft_of(&state, contract)
}

/// 保存人格草稿。
pub fn save_persona_draft_of(
    state: &AppState,
    contract: PersonaContract,
) -> Result<PersonaRelease, String> {
    let repos = lock(state)?;
    人格命令::new(&*repos.persona, &*repos.tasks, &state.instance.person_id)
        .挂上事件(&*state.events)
        .保存草稿(contract)
        .map_err(to_string)
}

/// 发布人格版本。
///
/// 发布必须带审批人与评测记录，并留下明确的回滚目标。
#[tauri::command]
pub fn publish_persona(
    state: State<'_, AppState>,
    release_id: String,
    approved_by: String,
    evaluation_id: String,
) -> Result<PersonaRelease, String> {
    publish_persona_of(&state, &release_id, &approved_by, &evaluation_id)
}

/// 发布人格版本。
pub fn publish_persona_of(
    state: &AppState,
    release_id: &str,
    approved_by: &str,
    evaluation_id: &str,
) -> Result<PersonaRelease, String> {
    let repos = lock(state)?;
    人格命令::new(&*repos.persona, &*repos.tasks, &state.instance.person_id)
        .挂上事件(&*state.events)
        .发布(release_id, approved_by, evaluation_id)
        .map_err(to_string)
}

/// 回滚到历史版本。
#[tauri::command]
pub fn rollback_persona(
    state: State<'_, AppState>,
    target_release_id: String,
    approved_by: String,
    evaluation_id: String,
) -> Result<PersonaRelease, String> {
    rollback_persona_of(&state, &target_release_id, &approved_by, &evaluation_id)
}

/// 回滚到历史版本。
pub fn rollback_persona_of(
    state: &AppState,
    target_release_id: &str,
    approved_by: &str,
    evaluation_id: &str,
) -> Result<PersonaRelease, String> {
    let repos = lock(state)?;
    人格命令::new(&*repos.persona, &*repos.tasks, &state.instance.person_id)
        .挂上事件(&*state.events)
        .回滚(target_release_id, approved_by, evaluation_id)
        .map_err(to_string)
}

/// 比较两个版本，返回发生变化的字段。
#[tauri::command]
pub fn compare_persona_versions(
    state: State<'_, AppState>,
    left_release_id: String,
    right_release_id: String,
) -> Result<Vec<FieldChange>, String> {
    compare_persona_versions_of(&state, &left_release_id, &right_release_id)
}

/// 比较两个版本，返回发生变化的字段。
pub fn compare_persona_versions_of(
    state: &AppState,
    left_release_id: &str,
    right_release_id: &str,
) -> Result<Vec<FieldChange>, String> {
    let repos = lock(state)?;
    人格命令::new(&*repos.persona, &*repos.tasks, &state.instance.person_id)
        .挂上事件(&*state.events)
        .比较版本(left_release_id, right_release_id)
        .map_err(to_string)
}

/// 锁住两个仓储。
///
/// SQLite 连接是 `Send` 但不是 `Sync`，只能串行访问；命令本身很轻，
/// 持锁时间可以忽略。
struct Repos<'a> {
    persona: std::sync::MutexGuard<'a, OwnedPersonaRepository>,
    tasks: std::sync::MutexGuard<'a, OwnedTaskRepository>,
}

fn lock(state: &AppState) -> Result<Repos<'_>, String> {
    let persona = state
        .persona
        .lock()
        .map_err(|_| "人格仓储不可用".to_string())?;
    let tasks = state
        .tasks
        .lock()
        .map_err(|_| "任务仓储不可用".to_string())?;
    Ok(Repos { persona, tasks })
}

/// 把编排层错误转成前端可读的字符串。
fn to_string(error: vp_application::services::persona::PersonaError) -> String {
    error.to_string()
}
