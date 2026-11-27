//! v-people 桌面端壳。
//!
//! 这里是组合根：装配具体存储、运行时与应用服务，并把它们暴露给前端。
//! `kernel.md` §8.1 的依赖约束不禁止组合根同时依赖编排层与存储层——
//! 它禁止的是**编排层或运行时**依赖具体存储实现。

pub mod commands;

use std::sync::Mutex;

use tauri::Manager;
use vp_storage::bootstrap::{database_path, ensure_instance, InstanceInfo};
use vp_storage::repository::OwnedPersonRepository;

pub use commands::InstanceInfoDto;

/// 首次启动创建的数字人名称。
const DEFAULT_PERSON_NAME: &str = "v-people";

/// 应用状态：当前实例信息与其数字人仓储。
#[derive(Debug)]
pub struct AppState {
    pub instance: InstanceInfo,
    /// 数字人仓储。
    ///
    /// SQLite 连接是 `Send` 但不是 `Sync`，而 Tauri 要求托管状态
    /// `Send + Sync`，因此用互斥锁包一层。
    pub people: Mutex<OwnedPersonRepository>,
}

/// 启动桌面端。
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![commands::get_instance_info])
        .setup(|app| {
            // 一个应用实例对应一个独立的数据目录（kernel.md §11）。
            let root = app.path().app_data_dir()?;
            let instance = ensure_instance(&root, DEFAULT_PERSON_NAME)?;
            let people = OwnedPersonRepository::open(&database_path(&root))?;
            app.manage(AppState {
                instance,
                people: Mutex::new(people),
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("启动 v-people 桌面端失败");
}
