//! 首次启动向导命令。
//!
//! 依据 `docs/design-alignment-v1.0.md` G-08：首版向导可简化。
//!
//! 文件级的事在存储层做（`vp_storage::setup`），这里只是把它接到
//! 界面上——组合根知道实例根目录在哪。

use serde::Serialize;
use tauri::State;
use vp_storage::setup::{self, SetupStatus};

use crate::AppState;

/// 向导状态。
///
/// 字段名沿用后端的 snake_case 序列化结果，与前端 TypeScript 接口同名。
#[derive(Debug, Clone, Serialize)]
pub struct SetupStatusDto {
    /// 是否已经不需要走向导了。
    pub setup_completed: bool,
    /// 数字人当前显示名。
    pub display_name: String,
    /// 数字人标识。
    pub person_id: String,
    /// 实例根目录。
    pub root: String,
    /// 当前数据库 schema 版本。
    pub schema_version: i64,
}

/// 读向导状态。
#[tauri::command]
pub fn get_setup_status(state: State<'_, AppState>) -> Result<SetupStatusDto, String> {
    get_setup_status_of(&state)
}

/// 读向导状态。
pub fn get_setup_status_of(state: &AppState) -> Result<SetupStatusDto, String> {
    let 状态 = setup::setup_status(&state.instance.root).map_err(to_string)?;
    Ok(to_dto(状态))
}

/// 标记向导已完成。
#[tauri::command]
pub fn complete_setup(state: State<'_, AppState>) -> Result<(), String> {
    complete_setup_of(&state)
}

/// 标记向导已完成。
pub fn complete_setup_of(state: &AppState) -> Result<(), String> {
    setup::complete_setup(&state.instance.root).map_err(to_string)
}

/// 改数字人显示名。
///
/// 返回改完之后的向导状态：界面上一次就能拿到新名字，
/// 不用再问一遍。
#[tauri::command]
pub fn rename_person(
    state: State<'_, AppState>,
    display_name: String,
) -> Result<SetupStatusDto, String> {
    rename_person_of(&state, &display_name)
}

/// 改数字人显示名。
pub fn rename_person_of(state: &AppState, display_name: &str) -> Result<SetupStatusDto, String> {
    setup::rename_person(&state.instance.root, display_name).map_err(to_string)?;
    get_setup_status_of(state)
}

/// 向导状态转成前端要的形状。
fn to_dto(状态: SetupStatus) -> SetupStatusDto {
    SetupStatusDto {
        setup_completed: 状态.setup_completed,
        display_name: 状态.display_name,
        person_id: 状态.person_id,
        root: 状态.root,
        schema_version: 状态.schema_version,
    }
}

/// 把错误转成前端可读的字符串。
fn to_string<E: std::fmt::Display>(error: E) -> String {
    error.to_string()
}
