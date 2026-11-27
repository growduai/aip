//! v-people 桌面端壳。
//!
//! 这里是组合根：装配具体存储、运行时与应用服务，并把它们暴露给前端。
//! `kernel.md` §8.1 的依赖约束不禁止组合根同时依赖编排层与存储层——
//! 它禁止的是**编排层或运行时**依赖具体存储实现。

pub mod commands;

use tauri::Manager;
use vp_storage::bootstrap::{ensure_instance, InstanceInfo};

pub use commands::InstanceInfoDto;

/// 首次启动创建的���字人名称。
const DEFAULT_PERSON_NAME: &str = "v-people";

/// 应用状态：当前实例信息。
#[derive(Debug, Clone)]
pub struct AppState {
    pub instance: InstanceInfo,
}

/// 启动桌面端。
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![commands::get_instance_info])
        .setup(|app| {
            // 一个应用实例对应一个独立的数据目录（kernel.md §11）。
            let root = app.path().app_data_dir()?;
            let instance = ensure_instance(&root, DEFAULT_PERSON_NAME)?;
            app.manage(AppState { instance });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("启动 v-people 桌面端失败");
}
