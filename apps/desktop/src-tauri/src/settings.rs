//! 设置命令：Tauri 适配层。
//!
//! 规则在 `vp_application::commands::settings`（`docs/kernel.md` §9）。
//! 这一层只做三件事：取状态、装配依赖、转发。
//!
//! 每个命令分两层：带 `#[tauri::command]` 的薄壳只负责取状态，
//! 真正的逻辑在 `*_of(&AppState)` 里——后者可以被测试直接调用。

use tauri::State;
use vp_domain::settings::{CapabilityConfig, ModelProfile, ProviderConfig};

use crate::AppState;

use vp_application::commands::settings::设置命令;

/// 供应方配置详情从命令层来——它是前后端之间的词汇。
pub use vp_application::commands::settings::ProviderConfigDetail;

/// 本地模型的状态从命令层来——它是前后端之间的词汇。
pub use vp_application::commands::settings::本地模型状态;

/// 实例目录清单从命令层来——它是前后端之间的词汇。
pub use vp_domain::instance::InstancePaths;

/// 列出全部模型供应方配置。
#[tauri::command]
pub fn list_provider_configs(state: State<'_, AppState>) -> Result<Vec<ProviderConfig>, String> {
    list_provider_configs_of(&state)
}

/// 列出全部模型供应方配置。
pub fn list_provider_configs_of(state: &AppState) -> Result<Vec<ProviderConfig>, String> {
    let 仓储 = 锁配置仓储(state)?;
    设置命令::new(&*仓储, &state.maintenance)
        .供应方列表()
        .map_err(to_string)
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
    设置命令::new(&*仓储, &state.maintenance)
        .保存供应方(provider)
        .map_err(to_string)
}

/// 读一个模型供应方的配置详情。
///
/// **只给非密信息**：密钥引用本身不出去，只给「配了没有」
/// （`docs/kernel.md` §11.2）。
#[tauri::command]
pub fn get_provider_config(
    state: State<'_, AppState>,
    provider_id: String,
) -> Result<ProviderConfigDetail, String> {
    get_provider_config_of(&state, &provider_id)
}

/// 读一个模型供应方的配置详情。
pub fn get_provider_config_of(
    state: &AppState,
    provider_id: &str,
) -> Result<ProviderConfigDetail, String> {
    let 仓储 = 锁配置仓储(state)?;
    设置命令::new(&*仓储, &state.maintenance)
        .供应方详情(provider_id)
        .map_err(to_string)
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
    设置命令::new(&*仓储, &state.maintenance)
        .模型档案列表(provider_id)
        .map_err(to_string)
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
    设置命令::new(&*仓储, &state.maintenance)
        .保存模型档案(profile)
        .map_err(to_string)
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
    设置命令::new(&*仓储, &state.maintenance)
        .能力配置列表(person_id)
        .map_err(to_string)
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
    设置命令::new(&*仓储, &state.maintenance)
        .能力配置(capability, person_id)
        .map_err(to_string)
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
    设置命令::new(&*仓储, &state.maintenance)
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
    let 仓储 = 锁配置仓储(state)?;
    设置命令::new(&*仓储, &state.maintenance).实例目录清单()
}

/// 读本地模型的地址。
///
/// 没配就是空字符串——不是一个猜的地址。
#[tauri::command]
pub fn local_model_get_endpoint(state: State<'_, AppState>) -> Result<String, String> {
    local_model_get_endpoint_of(&state)
}

/// 读本地模型的地址。
pub fn local_model_get_endpoint_of(state: &AppState) -> Result<String, String> {
    let 仓储 = 锁配置仓储(state)?;
    设置命令::new(&*仓储, &state.maintenance).本地模型地址()
}

/// 存本地模型的地址。
///
/// **只存地址**：本机推理服务默认没有密钥，
/// 这里也不存密钥、也不存密钥引用。
#[tauri::command]
pub fn local_model_save_endpoint(
    state: State<'_, AppState>,
    endpoint: String,
) -> Result<String, String> {
    local_model_save_endpoint_of(&state, &endpoint)
}

/// 存本地模型的地址。
pub fn local_model_save_endpoint_of(state: &AppState, endpoint: &str) -> Result<String, String> {
    let 仓储 = 锁配置仓储(state)?;
    设置命令::new(&*仓储, &state.maintenance).保存本地模型地址(endpoint)
}

/// 读本机服务上的模型清单。
///
/// **真的发请求**（`GET {地址}/models`）：发不出去就报错，
/// 不返回一个空的、更不退回本机 mock。
#[tauri::command]
pub fn local_model_list(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    local_model_list_of(&state)
}

/// 读本机服务上的模型清单。
pub fn local_model_list_of(state: &AppState) -> Result<Vec<String>, String> {
    let 仓储 = 锁配置仓储(state)?;
    设置命令::new(&*仓储, &state.maintenance).本地模型列表()
}

/// 本地模型的状态检查。
///
/// 真的去连一下：连上了就说连上了，连不上就说连不上。
#[tauri::command]
pub fn local_model_status(state: State<'_, AppState>) -> Result<本地模型状态, String> {
    local_model_status_of(&state)
}

/// 本地模型的状态检查。
pub fn local_model_status_of(state: &AppState) -> Result<本地模型状态, String> {
    let 仓储 = 锁配置仓储(state)?;
    设置命令::new(&*仓储, &state.maintenance).本地模型状态()
}

/// 选用本机服务上的一个模型：存成本地供应方的模型档案。
///
/// **档案由后端建**：界面只报「选了哪个模型」，
/// 档案归哪个供应方、标识怎么拼，规矩在命令层
/// （`docs/kernel.md` §2.13.4）。
#[tauri::command]
pub fn local_model_select(
    state: State<'_, AppState>,
    model: String,
) -> Result<ModelProfile, String> {
    local_model_select_of(&state, &model)
}

/// 选用本机服务上的一个模型：存成本地供应方的模型档案。
pub fn local_model_select_of(state: &AppState, model: &str) -> Result<ModelProfile, String> {
    let 仓储 = 锁配置仓储(state)?;
    设置命令::new(&*仓储, &state.maintenance).选用本地模型(model)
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
