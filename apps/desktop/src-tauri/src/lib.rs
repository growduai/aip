//! v-people 桌面端壳。
//!
//! 这里是组合根：装配具体存储、运行时与应用服务，并把它们暴露给前端。
//! `kernel.md` §8.1 的依赖约束不禁止组合根同时依赖编排层与存储层——
//! 它禁止的是**编排层或运行时**依赖具体存储实现。

pub mod commands;
pub mod knowledge;
pub mod memory;
pub mod persona;

use std::sync::Mutex;

use tauri::Manager;
use vp_storage::bootstrap::{database_path, ensure_instance, InstanceInfo};
use vp_storage::repository::{
    OwnedKnowledgeRepository, OwnedKnowledgeSearchRepository, OwnedMemoryRepository,
    OwnedPersonaRepository, OwnedPersonRepository, OwnedTaskRepository,
};

pub use commands::InstanceInfoDto;

/// 首次启动创建的数字人名称。
const DEFAULT_PERSON_NAME: &str = "v-people";

/// 应用状态：当前实例信息与其仓储。
#[derive(Debug)]
pub struct AppState {
    pub instance: InstanceInfo,
    /// 数字人主体仓储。
    ///
    /// SQLite 连接是 `Send` 但不是 `Sync`，而 Tauri 要求托管状态
    /// `Send + Sync`，因此用互斥锁包一层。
    pub people: Mutex<OwnedPersonRepository>,
    /// 人格仓储。
    pub persona: Mutex<OwnedPersonaRepository>,
    /// 任务仓储。
    pub tasks: Mutex<OwnedTaskRepository>,
    /// 知识仓储。
    pub knowledge: Mutex<OwnedKnowledgeRepository>,
    /// 知识检索仓储（全文索引）。
    pub knowledge_search: Mutex<OwnedKnowledgeSearchRepository>,
    /// 记忆仓储。
    pub memory: Mutex<OwnedMemoryRepository>,
}

/// 启动桌面端。
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            commands::get_instance_info,
            persona::get_persona,
            persona::list_persona_versions,
            persona::save_persona_draft,
            persona::publish_persona,
            persona::rollback_persona,
            persona::compare_persona_versions,
            knowledge::list_knowledge,
            knowledge::import_knowledge,
            knowledge::import_knowledge_file,
            knowledge::search_knowledge,
            knowledge::delete_knowledge,
            knowledge::review_knowledge,
            knowledge::reindex_knowledge,
            memory::list_memories,
            memory::propose_memory,
            memory::confirm_memory,
            memory::reject_memory,
            memory::revise_memory,
            memory::expire_memory,
            memory::merge_memory,
            memory::detect_memory_conflicts,
            memory::resolve_memory_conflict,
            memory::list_memory_events,
            memory::list_memory_sources,
        ])
        .setup(|app| {
            // 一个应用实例对应一个独立的数据目录（kernel.md §11）。
            let root = app.path().app_data_dir()?;
            let instance = ensure_instance(&root, DEFAULT_PERSON_NAME)?;
            let db_path = database_path(&root);
            let people = OwnedPersonRepository::open(&db_path)?;
            let persona = OwnedPersonaRepository::open(&db_path)?;
            let tasks = OwnedTaskRepository::open(&db_path)?;
            let knowledge = OwnedKnowledgeRepository::open(&db_path)?;
            let knowledge_search = OwnedKnowledgeSearchRepository::open(&db_path)?;
            let memory = OwnedMemoryRepository::open(&db_path)?;
            app.manage(AppState {
                instance,
                people: Mutex::new(people),
                persona: Mutex::new(persona),
                tasks: Mutex::new(tasks),
                knowledge: Mutex::new(knowledge),
                knowledge_search: Mutex::new(knowledge_search),
                memory: Mutex::new(memory),
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("启动 v-people 桌面端失败");
}
