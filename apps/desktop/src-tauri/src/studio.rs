//! 创作命令：把前端意图翻译成编排层调用。
//!
//! 依据 `ui.md` §4.6：创作工坊把数字人的人格与知识投影到具体表达形式，
//! 产物统一进 Artifacts，「我的作品」展示最近产物。
//!
//! 每个命令分两层：带 `#[tauri::command]` 的薄壳只负责取状态，
//! 真正的逻辑在 `*_of(&AppState)` 里——后者可以被测试直接调用
//! （Tauri 的 `State` 没有公开构造方式）。

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use serde::Serialize;
use tauri::State;
use vp_application::services::multimodal::{MultimodalRequest, MultimodalService};
use vp_application::services::studio::StudioService;
use vp_domain::artifact::{Artifact, Modality, Provenance};
use vp_domain::expression_asset::IdentityAsset;
use vp_domain::ports::{ArtifactRepository, IdentityAssetRepository};
use vp_domain::task::{Task, TaskExecutionOptions};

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

/// 一次多模态表达的结果。
#[derive(Debug, Clone, Serialize)]
pub struct MultimodalRun {
    /// 共享的内容中间层标识。
    ///
    /// 每个产物都记着它：这几个产物说的是同一件事。
    pub content_ir_id: String,
    /// 内容中间层在磁盘上的位置。
    pub content_ir_path: String,
    /// 这一轮产出的产物。
    pub artifacts: Vec<Artifact>,
}

/// 一次多模态表达。
///
/// 一次调用产出多个模态，它们共享同一份内容中间层
/// （`kernel.md` §13.6）。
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
    let 服务 = MultimodalService::new(&环境, &*身份资产);
    let person_id = state.instance.person_id.clone();

    let 结局 = 服务
        .express(MultimodalRequest {
            person_id,
            task_id: None,
            input,
            modalities,
            scopes,
        })
        .map_err(to_string)?;

    Ok(MultimodalRun {
        content_ir_id: 结局.ir.ir_id.clone(),
        content_ir_path: 环境
            .assets_dir
            .join("content-ir")
            .join(format!("{}.json", 结局.ir.ir_id))
            .to_string_lossy()
            .to_string(),
        artifacts: 结局.artifacts,
    })
}

/// 列出身份资产。
///
/// 声音与视觉资产带着授权信息：界面上要让人看得见
/// 「这个声音是谁的、还能用到什么时候」（`kernel.md` §2.11）。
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
    身份资产.list_assets(None).map_err(to_string)
}

/// 创建一个创作任务。
///
/// 任务先落库，界面上立刻能看到它；跑起来是另一次调用。
///
/// `options` 是用户选好的执行上下文（`ui.md` §4.6.3）：
/// 人格版本、知识范围、记忆范围、模型档案。
/// 选项跟着任务走，隔一会儿才跑或者重试时用的还是同一份选择。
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
    let 服务 = StudioService::new(&环境)
        .with_skills(&*仓储.skills)
        .with_memory(&*仓储.memory)
        .with_settings(&*仓储.settings)
        .with_audit(&*仓储.audits);
    let person_id = state.instance.person_id.clone();

    服务
        .create_task(&person_id, &task_type, &input, options)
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
    let 服务 = StudioService::new(&环境)
        .with_skills(&*仓储.skills)
        .with_memory(&*仓储.memory)
        .with_settings(&*仓储.settings)
        .with_audit(&*仓储.audits);

    let 结局 = 服务.run(&task_id).map_err(to_string)?;

    Ok(StudioRun {
        task: 结局.task,
        artifacts: 结局.artifacts,
        output: 结局.output,
    })
}

/// 产物的内容。
///
/// 文本类产物给正文，二进制类产物给 base64——
/// 界面要能预览正文、播放音频、显示图片（`ui.md` §5.6）。
#[derive(Debug, Clone, Serialize)]
pub struct ArtifactContent {
    /// 产物标识。
    pub artifact_id: String,
    /// 产物模态。
    pub modality: Modality,
    /// 媒体类型。
    pub mime_type: String,
    /// 产物在磁盘上的位置。
    pub path: String,
    /// 产物的字节数。
    pub size_bytes: i64,
    /// 文本类产物的正文。
    pub text: Option<String>,
    /// 二进制类产物的内容（base64）。
    pub data_base64: Option<String>,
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
    let 仓储 = 锁执行仓储(state)?;
    let artifact = 仓储
        .artifacts
        .load_artifact(&artifact_id)
        .map_err(to_string)?
        .ok_or_else(|| format!("找不到产物：{artifact_id}"))?;

    let 字节 = std::fs::read(&artifact.path).map_err(|错误| format!("读取产物失败：{错误}"))?;
    let mime_type = artifact
        .mime_type
        .clone()
        .unwrap_or_else(|| "application/octet-stream".to_string());
    // 文本类产物给正文，二进制类产物给 base64：
    // 界面要能显示正文、播音频、看图片（`ui.md` §5.6）。
    let 是文本 = mime_type.starts_with("text/") || mime_type == "application/json";

    Ok(ArtifactContent {
        artifact_id: artifact.artifact_id.clone(),
        modality: artifact.modality,
        mime_type,
        path: artifact.path.clone(),
        size_bytes: artifact.size_bytes.unwrap_or(字节.len() as i64),
        text: 是文本.then(|| String::from_utf8_lossy(&字节).to_string()),
        data_base64: (!是文本).then(|| BASE64.encode(&字节)),
    })
}

/// 导出一个产物。
#[tauri::command]
pub fn export_artifact(state: State<'_, AppState>, artifact_id: String) -> Result<String, String> {
    export_artifact_of(&state, artifact_id)
}

/// 导出一个产物。
///
/// 导出是**拷贝**：原件还在资产目录里，导出件另存一份。
/// 产物是数字人的劳动成果，不能因为导出一次就少了一份（`kernel.md` §7.4）。
pub fn export_artifact_of(state: &AppState, artifact_id: String) -> Result<String, String> {
    let 仓储 = 锁执行仓储(state)?;
    let artifact = 仓储
        .artifacts
        .load_artifact(&artifact_id)
        .map_err(to_string)?
        .ok_or_else(|| format!("找不到产物：{artifact_id}"))?;

    let 源 = std::path::PathBuf::from(&artifact.path);
    if !源.exists() {
        return Err(format!("产物文件不在磁盘上：{}", artifact.path));
    }
    std::fs::create_dir_all(&state.exports_dir)
        .map_err(|错误| format!("建导出目录失败：{错误}"))?;

    let 文件名 = 源
        .file_name()
        .map(|名| 名.to_string_lossy().to_string())
        .unwrap_or_else(|| artifact.artifact_id.clone());
    // 文件名带上产物标识：不同产物可能同名，导出件不能互相覆盖。
    let 目标 = state
        .exports_dir
        .join(format!("{}-{}", artifact.artifact_id, 文件名));
    std::fs::copy(&源, &目标).map_err(|错误| format!("导出失败：{错误}"))?;

    Ok(目标.to_string_lossy().to_string())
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
    let 服务 = StudioService::new(&环境)
        .with_skills(&*仓储.skills)
        .with_memory(&*仓储.memory)
        .with_settings(&*仓储.settings)
        .with_audit(&*仓储.audits);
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
    let 服务 = StudioService::new(&环境)
        .with_skills(&*仓储.skills)
        .with_memory(&*仓储.memory)
        .with_settings(&*仓储.settings)
        .with_audit(&*仓储.audits);

    服务.provenance(&artifact_id).map_err(to_string)
}

/// 把编排层错误转成前端可读的字符串。
fn to_string<E: std::fmt::Display>(error: E) -> String {
    error.to_string()
}
