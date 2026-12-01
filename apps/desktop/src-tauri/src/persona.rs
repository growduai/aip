//! 人格命令：把前端意图翻译成编排层调用。
//!
//! 人格相关的 JSON 字段沿用 `kernel.md` §2.1.1 的 snake_case，
//! 与人格契约的权威示例一致。
//!
//! 每个命令分两层：带 `#[tauri::command]` 的薄壳只负责取状态，
//! 真正的逻辑在 `*_of(&AppState)` 里——后者可以被测试直接调用
//! （Tauri 的 `State` 没有公开构造方式）。

use serde::Serialize;
use tauri::State;
use vp_application::services::persona::{PersonaError, PersonaService};
use vp_domain::persona::{PersonaContract, PersonaRelease, ReleaseStatus};
use vp_persona_runtime::{FieldChange, PersonaAnchor};
use vp_storage::repository::{OwnedPersonaRepository, OwnedTaskRepository};

use crate::AppState;

/// 人格详情：契约全量 + 版本信息 + 预览所需内容。
#[derive(Debug, Clone, Serialize)]
pub struct PersonaDetail {
    /// 当前生效的发布版本。还没有发布时为空。
    pub release_id: Option<String>,
    /// 回滚目标：上一生效版本。还没有上一版时为空。
    ///
    /// `kernel.md` §7.3 说「回滚目标由 `persona_releases.previous_release_id`
    /// 提供，保证『有明确回滚目标』不是空话」——界面上那一栏得显示它，
    /// 不能拿当前版本顶替。
    pub previous_release_id: Option<String>,
    pub status: Option<ReleaseStatus>,
    /// 人格契约全量。
    pub contract: PersonaContract,
    /// 红线约束。
    pub redlines: Vec<String>,
    /// Persona Anchor：身份与核心立场的基准。
    pub anchor: Option<PersonaAnchor>,
}

/// 读取当前人格。
#[tauri::command]
pub fn get_persona(state: State<'_, AppState>) -> Result<PersonaDetail, String> {
    get_persona_of(&state)
}

/// 读取当前人格。
pub fn get_persona_of(state: &AppState) -> Result<PersonaDetail, String> {
    let repos = lock(state)?;
    let service = PersonaService::new(&*repos.persona, &*repos.tasks);
    let person_id = state.instance.person_id.clone();

    let Some(release) = service.active_release(&person_id).map_err(to_string)? else {
        return Ok(PersonaDetail {
            release_id: None,
            previous_release_id: None,
            status: None,
            contract: PersonaContract {
                person_id: person_id.clone(),
                ..Default::default()
            },
            redlines: Vec::new(),
            anchor: None,
        });
    };

    let contract = service
        .contract_of_release(&release.release_id)
        .map_err(to_string)?;
    let anchor = release
        .anchor_snapshot
        .as_deref()
        .and_then(|snapshot| PersonaAnchor::from_snapshot(snapshot).ok());

    Ok(PersonaDetail {
        release_id: Some(release.release_id),
        previous_release_id: release.previous_release_id.clone(),
        status: Some(release.status),
        redlines: contract.identity.redlines.clone(),
        contract,
        anchor,
    })
}

/// 列出全部人格版本。
#[tauri::command]
pub fn list_persona_versions(state: State<'_, AppState>) -> Result<Vec<PersonaRelease>, String> {
    list_persona_versions_of(&state)
}

/// 列出全部人格版本。
pub fn list_persona_versions_of(state: &AppState) -> Result<Vec<PersonaRelease>, String> {
    let repos = lock(state)?;
    let service = PersonaService::new(&*repos.persona, &*repos.tasks);
    let person_id = state.instance.person_id.clone();

    service.list_versions(&person_id).map_err(to_string)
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
    let service = PersonaService::new(&*repos.persona, &*repos.tasks);
    let person_id = state.instance.person_id.clone();

    // 复用还没发布的草稿；已经发布的版本绝不能被草稿覆盖——
    // 覆盖会让历史版本凭空消失。
    let release_id = service
        .list_versions(&person_id)
        .map_err(to_string)?
        .into_iter()
        .find(|release| release.status == ReleaseStatus::Draft)
        .map(|release| release.release_id)
        .unwrap_or_else(|| format!("draft-{person_id}-{}", uuid::Uuid::new_v4()));

    service.save_draft(&contract, &release_id).map_err(to_string)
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
    let service = PersonaService::new(&*repos.persona, &*repos.tasks);

    service
        .publish(release_id, approved_by, evaluation_id)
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
    let service = PersonaService::new(&*repos.persona, &*repos.tasks);

    service
        .rollback(target_release_id, approved_by, evaluation_id)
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
    let service = PersonaService::new(&*repos.persona, &*repos.tasks);

    service
        .compare_versions(left_release_id, right_release_id)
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
fn to_string(error: PersonaError) -> String {
    error.to_string()
}
