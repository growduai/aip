//! Tauri 命令：把前端意图翻译成应用服务调用。

use serde::Serialize;
use tauri::State;
use vp_application::services::instance::InstanceService;

use crate::AppState;

/// 供前端消费的实例信息。
///
/// 字段名必须与 `apps/desktop/contract/instance-info.json` 一致，
/// 因此序列化统一用 camelCase，与前端 TypeScript 接口同名。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceInfoDto {
    pub instance_id: String,
    pub person_id: String,
    pub display_name: String,
    pub schema_version: i64,
    pub root: String,
    pub person_created: bool,
}

/// 汇总当前实例信息。
///
/// 数字人显示名实时经由仓储接口读取（编排层 → 接口 → 适配器），
/// 不回吐启动时的快照。
pub fn instance_info(state: &AppState) -> Result<InstanceInfoDto, String> {
    let instance = &state.instance;
    let root = instance.root.to_string_lossy().to_string();

    let people = state
        .people
        .lock()
        .map_err(|_| "数字人仓储不可用".to_string())?;

    let overview = InstanceService::new(&*people)
        .overview(
            &instance.instance_id,
            &instance.person_id,
            instance.schema_version,
            &root,
        )
        .map_err(|error| error.to_string())?;

    Ok(InstanceInfoDto {
        instance_id: overview.instance_id,
        person_id: overview.person_id,
        display_name: overview.display_name,
        schema_version: overview.schema_version,
        root: overview.root,
        person_created: instance.person_created,
    })
}

/// 读取当前实例信息。
#[tauri::command]
pub fn get_instance_info(state: State<'_, AppState>) -> Result<InstanceInfoDto, String> {
    instance_info(&state)
}
