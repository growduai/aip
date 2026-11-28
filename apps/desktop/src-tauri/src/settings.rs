//! 设置命令：模型供应方、模型档案、能力配置与实例目录清单。
//!
//! 依据 `ui.md` §4.8 的设置页：模型配置、本地模型、语音配置、
//! 知识核验设置、隐私设置与数据管理。
//!
//! 每个命令分两层：带 `#[tauri::command]` 的薄壳只负责取状态，
//! 真正的逻辑在 `*_of(&AppState)` 里——后者可以被测试直接调用。

use serde::Serialize;
use tauri::State;
use vp_application::services::settings::SettingsService;
use vp_domain::settings::{CapabilityConfig, ModelProfile, ProviderConfig};

use crate::AppState;

/// 实例的目录清单。
///
/// `ui.md` §4.8「数据管理」要展示这六个位置：
/// 实例目录、数据库、文件资产、模型文件、日志与备份。
#[derive(Debug, Clone, Serialize)]
pub struct InstancePaths {
    /// 实例根目录。
    pub root: String,
    /// SQLite 数据库位置。
    pub database: String,
    /// 文件资产目录。
    pub assets: String,
    /// 模型文件目录。
    pub models: String,
    /// 日志目录。
    pub logs: String,
    /// 备份目录。
    pub backups: String,
}

/// 列出全部模型供应方配置。
#[tauri::command]
pub fn list_provider_configs(state: State<'_, AppState>) -> Result<Vec<ProviderConfig>, String> {
    list_provider_configs_of(&state)
}

/// 列出全部模型供应方配置。
pub fn list_provider_configs_of(state: &AppState) -> Result<Vec<ProviderConfig>, String> {
    let 仓储 = 锁配置仓储(state)?;
    let 服务 = SettingsService::new(&*仓储);
    服务.供应方列表().map_err(to_string)
}

/// 保存一个模型供应方配置。
#[tauri::command]
pub fn save_provider_config(
    state: State<'_, AppState>,
    provider: ProviderConfig,
) -> Result<ProviderConfig, String> {
    save_provider_config_of(&state, provider)
}

/// 保存一个模型供应方配置。
pub fn save_provider_config_of(
    state: &AppState,
    provider: ProviderConfig,
) -> Result<ProviderConfig, String> {
    let 仓储 = 锁配置仓储(state)?;
    let 服务 = SettingsService::new(&*仓储);
    服务.保存供应方(provider).map_err(to_string)
}

/// 列出模型档案。
#[tauri::command]
pub fn list_model_profiles(
    state: State<'_, AppState>,
    provider_id: Option<String>,
) -> Result<Vec<ModelProfile>, String> {
    list_model_profiles_of(&state, provider_id.as_deref())
}

/// 列出模型档案。
pub fn list_model_profiles_of(
    state: &AppState,
    provider_id: Option<&str>,
) -> Result<Vec<ModelProfile>, String> {
    let 仓储 = 锁配置仓储(state)?;
    let 服务 = SettingsService::new(&*仓储);
    服务.模型档案列表(provider_id).map_err(to_string)
}

/// 保存一个模型档案。
#[tauri::command]
pub fn save_model_profile(
    state: State<'_, AppState>,
    profile: ModelProfile,
) -> Result<ModelProfile, String> {
    save_model_profile_of(&state, profile)
}

/// 保存一个模型档案。
pub fn save_model_profile_of(
    state: &AppState,
    profile: ModelProfile,
) -> Result<ModelProfile, String> {
    let 仓储 = 锁配置仓储(state)?;
    let 服务 = SettingsService::new(&*仓储);
    服务.保存模型档案(profile).map_err(to_string)
}

/// 列出能力配置。
#[tauri::command]
pub fn list_capability_configs(
    state: State<'_, AppState>,
    person_id: Option<String>,
) -> Result<Vec<CapabilityConfig>, String> {
    list_capability_configs_of(&state, person_id.as_deref())
}

/// 列出能力配置。
pub fn list_capability_configs_of(
    state: &AppState,
    person_id: Option<&str>,
) -> Result<Vec<CapabilityConfig>, String> {
    let 仓储 = 锁配置仓储(state)?;
    let 服务 = SettingsService::new(&*仓储);
    服务.能力配置列表(person_id).map_err(to_string)
}

/// 读一项能力配置。
#[tauri::command]
pub fn get_capability_config(
    state: State<'_, AppState>,
    capability: String,
    person_id: Option<String>,
) -> Result<CapabilityConfig, String> {
    get_capability_config_of(&state, &capability, person_id.as_deref())
}

/// 读一项能力配置。
pub fn get_capability_config_of(
    state: &AppState,
    capability: &str,
    person_id: Option<&str>,
) -> Result<CapabilityConfig, String> {
    let 仓储 = 锁配置仓储(state)?;
    let 服务 = SettingsService::new(&*仓储);
    服务.能力配置(capability, person_id).map_err(to_string)
}

/// 设一个能力开关。
#[tauri::command]
pub fn set_capability_switch(
    state: State<'_, AppState>,
    capability: String,
    person_id: Option<String>,
    key: String,
    value: bool,
) -> Result<CapabilityConfig, String> {
    set_capability_switch_of(&state, &capability, person_id.as_deref(), &key, value)
}

/// 设一个能力开关。
pub fn set_capability_switch_of(
    state: &AppState,
    capability: &str,
    person_id: Option<&str>,
    key: &str,
    value: bool,
) -> Result<CapabilityConfig, String> {
    let 仓储 = 锁配置仓储(state)?;
    let 服务 = SettingsService::new(&*仓储);
    服务
        .设开关(capability, person_id, key, value)
        .map_err(to_string)
}

/// 列出实例的目录清单。
#[tauri::command]
pub fn list_instance_paths(state: State<'_, AppState>) -> Result<InstancePaths, String> {
    list_instance_paths_of(&state)
}

/// 列出实例的目录清单。
pub fn list_instance_paths_of(state: &AppState) -> Result<InstancePaths, String> {
    let root = state.instance.root.clone();
    let data = root.join("data");

    Ok(InstancePaths {
        root: root.to_string_lossy().to_string(),
        database: vp_storage::bootstrap::database_path(&root)
            .to_string_lossy()
            .to_string(),
        assets: data.join("assets").to_string_lossy().to_string(),
        models: data.join("models").to_string_lossy().to_string(),
        logs: data.join("logs").to_string_lossy().to_string(),
        backups: data.join("backups").to_string_lossy().to_string(),
    })
}

/// 锁住配置仓储。
fn 锁配置仓储(
    state: &AppState,
) -> Result<
    std::sync::MutexGuard<'_, vp_storage::repository::OwnedSettingsRepository>,
    String,
> {
    state
        .settings
        .lock()
        .map_err(|_| "配置仓储不可用".to_string())
}

/// 把编排层错误转成前端可读的字符串。
fn to_string<E: std::fmt::Display>(error: E) -> String {
    error.to_string()
}
