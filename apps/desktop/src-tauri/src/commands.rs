//! 实例信息命令：Tauri 适配层。
//!
//! 业务规则在 `vp_application::commands::instance`（`docs/kernel.md` §9）。

use tauri::State;

use crate::AppState;

/// 实例信息从命令层来——它就是前后端之间的词汇。
pub use vp_application::commands::instance::InstanceInfoDto;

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

    vp_application::commands::instance::实例命令::new(&*people)
        .汇总实例信息(
            &instance.instance_id,
            &instance.person_id,
            instance.schema_version,
            &root,
            instance.person_created,
        )
        .map_err(|error| error.to_string())
}

/// 读取当前实例信息。
#[tauri::command]
pub fn get_instance_info(state: State<'_, AppState>) -> Result<InstanceInfoDto, String> {
    instance_info(&state)
}
