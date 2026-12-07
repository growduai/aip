//! 用户手册命令：Tauri 适配层。
//!
//! 手册的读法在 `vp_application::commands::help`（`docs/kernel.md` §9）。
//! 这一层只做一件事：把资源目录的位置告诉命令层。

use std::path::Path;

use tauri::AppHandle;
use tauri::Manager;

/// 用户手册从命令层来——它就是前后端之间的词汇。
pub use vp_application::commands::help::UserGuideDto;

/// 读用户手册。
#[tauri::command]
pub fn read_user_guide(app: AppHandle) -> Result<UserGuideDto, String> {
    let 资源目录 = app.path().resource_dir().ok();
    read_user_guide_of(资源目录.as_deref())
}

/// 读用户手册。
///
/// `resource_dir` 是打包后的资源目录；是 `None` 或文件不在，
/// 就用编译期内嵌的副本。
pub fn read_user_guide_of(resource_dir: Option<&Path>) -> Result<UserGuideDto, String> {
    vp_application::commands::help::读用户手册(resource_dir)
}
