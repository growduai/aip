//! Tauri 命令：把前端意图翻译成应用服务调用。

use serde::Serialize;
use tauri::State;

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

impl From<&vp_storage::bootstrap::InstanceInfo> for InstanceInfoDto {
    fn from(info: &vp_storage::bootstrap::InstanceInfo) -> Self {
        Self {
            instance_id: info.instance_id.clone(),
            person_id: info.person_id.clone(),
            display_name: info.display_name.clone(),
            schema_version: info.schema_version,
            root: info.root.to_string_lossy().to_string(),
            person_created: info.person_created,
        }
    }
}

/// 读取当前实例信息。
#[tauri::command]
pub fn get_instance_info(state: State<'_, AppState>) -> Result<InstanceInfoDto, String> {
    Ok(InstanceInfoDto::from(&state.instance))
}
