//! 创作命令：Tauri 适配层。
//!
//! 业务规则在 `vp_application::commands::studio`（`docs/kernel.md` §9）。
//! 这一层只做三件事：取状态、装配依赖、转发。
//!
//! 每个命令分两层：带 `#[tauri::command]` 的薄壳只负责取状态，
//! 真正的逻辑在 `*_of(&AppState)` 里——后者可以被测试直接调用
//! （Tauri 的 `State` 没有公开构造方式）。

use tauri::State;
use vp_application::commands::studio::{创作命令, 产物命令, 表达命令, 身份资产命令};
use vp_application::services::asset::保存声音资产入参;
use vp_domain::artifact::{Artifact, Modality, Provenance};
use vp_domain::expression_asset::IdentityAsset;
use vp_domain::task::{Task, TaskExecutionOptions};

use crate::execution::{组装环境, 锁执行仓储, 人格运行时};
use crate::AppState;

/// 三个 DTO 从命令层来——它们是前后端之间的词汇，改名要连着改契约。
pub use vp_application::commands::studio::{
    ArtifactContent, ArtifactDetail, ArtifactSummary, MultimodalRun, StudioRun,
};

/// 一次多模态表达。
#[tauri::command]
pub fn express_multimodal(
    state: State<'_, AppState>,
    input: String,
    modalities: Vec<Modality>,
    scopes: Vec<String>,
) -> Result<MultimodalRun, String> {
    express_multimodal_of(&state, input, modalities, scopes)
}

/// 一次多模态表达。
pub fn express_multimodal_of(
    state: &AppState,
    input: String,
    modalities: Vec<Modality>,
    scopes: Vec<String>,
) -> Result<MultimodalRun, String> {
    let 仓储 = 锁执行仓储(state)?;
    let 人格 = 人格运行时(&仓储);
    let 环境 = 组装环境(&仓储, &人格, state);
    let 身份资产 = state
        .identity_assets
        .lock()
        .map_err(|_| "身份资产仓储不可用".to_string())?;

    表达命令::new(&环境, &*身份资产, &state.instance.person_id).多模态表达(input, modalities, scopes)
}

/// 列出身份资产。
#[tauri::command]
pub fn list_identity_assets(state: State<'_, AppState>) -> Result<Vec<IdentityAsset>, String> {
    list_identity_assets_of(&state)
}

/// 列出身份资产。
pub fn list_identity_assets_of(state: &AppState) -> Result<Vec<IdentityAsset>, String> {
    let 身份资产 = state
        .identity_assets
        .lock()
        .map_err(|_| "身份资产仓储不可用".to_string())?;

    身份资产命令::new(&*身份资产, &state.instance.person_id).列出身份资产()
}

/// 保存一份声音资产。
#[tauri::command]
pub fn save_voice_asset(
    state: State<'_, AppState>,
    voice_id: String,
    pitch: Option<f64>,
    speed: Option<f64>,
    emotion: Option<String>,
) -> Result<IdentityAsset, String> {
    save_voice_asset_of(&state, voice_id, pitch, speed, emotion)
}

/// 保存一份声音资产。
///
/// **存的是新一版**：版本号 +1、校验和重算，旧版本留在清单里。
/// 音调、语速超范围的存不进去，报错原样透出去
/// （`docs/kernel.md` §2.11）。
pub fn save_voice_asset_of(
    state: &AppState,
    voice_id: String,
    pitch: Option<f64>,
    speed: Option<f64>,
    emotion: Option<String>,
) -> Result<IdentityAsset, String> {
    let 身份资产 = state
        .identity_assets
        .lock()
        .map_err(|_| "身份资产仓储不可用".to_string())?;

    身份资产命令::new(&*身份资产, &state.instance.person_id).保存声音资产(&保存声音资产入参 {
        voice_id,
        pitch,
        speed,
        emotion,
    })
}

/// 创建一个创作任务。
#[tauri::command]
pub fn create_studio_task(
    state: State<'_, AppState>,
    task_type: String,
    input: String,
    options: Option<TaskExecutionOptions>,
) -> Result<Task, String> {
    create_studio_task_of(&state, task_type, input, options)
}

/// 创建一个创作任务。
pub fn create_studio_task_of(
    state: &AppState,
    task_type: String,
    input: String,
    options: Option<TaskExecutionOptions>,
) -> Result<Task, String> {
    let 仓储 = 锁执行仓储(state)?;
    let 人格 = 人格运行时(&仓储);
    let 环境 = 组装环境(&仓储, &人格, state);

    创作命令::new(
        &环境,
        &*仓储.skills,
        &*仓储.memory,
        &*仓储.settings,
        &*仓储.audits,
        &state.instance.person_id,
    )
    .创建任务(task_type, input, options)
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

    创作命令::new(
        &环境,
        &*仓储.skills,
        &*仓储.memory,
        &*仓储.settings,
        &*仓储.audits,
        &state.instance.person_id,
    )
    .跑任务(task_id)
}

/// 读出一个产物的详情。
///
/// 详情 = 产物本体 + 溯源 + 内容摘要。溯源另有一个命令，
/// 这里带上它是因为详情页要一次看全：产物是什么、从哪儿来、还在不在。
#[tauri::command]
pub fn get_artifact(state: State<'_, AppState>, artifact_id: String) -> Result<ArtifactDetail, String> {
    get_artifact_of(&state, artifact_id)
}

/// 读出一个产物的详情。
pub fn get_artifact_of(state: &AppState, artifact_id: String) -> Result<ArtifactDetail, String> {
    // 只锁产物仓储：读产物详情不跑任务，没必要等别的仓储。
    let 产物仓储 = state
        .artifacts
        .lock()
        .map_err(|_| "产物仓储不可用".to_string())?;

    产物命令::new(&*产物仓储).读产物详情(artifact_id)
}

/// 读出产物的内容。
#[tauri::command]
pub fn read_artifact_content(
    state: State<'_, AppState>,
    artifact_id: String,
) -> Result<ArtifactContent, String> {
    read_artifact_content_of(&state, artifact_id)
}

/// 读出产物的内容。
pub fn read_artifact_content_of(
    state: &AppState,
    artifact_id: String,
) -> Result<ArtifactContent, String> {
    // 只锁产物仓储：读产物内容不跑任务，没必要等别的仓储。
    let 产物仓储 = state
        .artifacts
        .lock()
        .map_err(|_| "产物仓储不可用".to_string())?;

    产物命令::new(&*产物仓储).读产物内容(artifact_id)
}

/// 导出一个产物。
#[tauri::command]
pub fn export_artifact(state: State<'_, AppState>, artifact_id: String) -> Result<String, String> {
    export_artifact_of(&state, artifact_id)
}

/// 导出一个产物。
///
/// 导出是**拷贝**：原件还在资产目录里，导出件另存一份。
/// 产物是数字人的劳动成果，不能因为导出一次就少了一份（`docs/kernel.md` §7.4）。
pub fn export_artifact_of(state: &AppState, artifact_id: String) -> Result<String, String> {
    let 产物仓储 = state
        .artifacts
        .lock()
        .map_err(|_| "产物仓储不可用".to_string())?;

    产物命令::new(&*产物仓储).导出产物(artifact_id, &state.exports_dir)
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

    创作命令::new(
        &环境,
        &*仓储.skills,
        &*仓储.memory,
        &*仓储.settings,
        &*仓储.audits,
        &state.instance.person_id,
    )
    .列出产物()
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

    创作命令::new(
        &环境,
        &*仓储.skills,
        &*仓储.memory,
        &*仓储.settings,
        &*仓储.audits,
        &state.instance.person_id,
    )
    .读产物溯源(artifact_id)
}
