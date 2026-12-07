//! 知识命令：Tauri 适配层。
//!
//! 业务规则在 `vp_application::commands::knowledge`（`docs/kernel.md` §9）。
//! 这一层只做三件事：取状态、装配依赖、转发。
//!
//! `*_of(&AppState)` 是给测试用的入口：Tauri 的 `State` 没有公开构造方式，
//! 测试没法凭空造一个，只能从 `AppState` 里取。

use std::sync::MutexGuard;

use tauri::State;
use vp_application::commands::knowledge::{知识资产目录, 知识命令};
use vp_domain::knowledge::{KnowledgeItem, SearchHit};
use vp_storage::repository::{
    OwnedEmbeddingRepository, OwnedKnowledgeRepository, OwnedKnowledgeSearchRepository,
    OwnedSettingsRepository,
};

use crate::AppState;

/// 导入请求与导入结果是前后端之间的词汇——原路径继续可用。
pub use vp_application::commands::knowledge::{
    ImportKnowledgeFileOutcome, ImportKnowledgeFileRequest, ImportKnowledgeOutcome,
    ImportKnowledgeRequest,
};

/// 列出当前数字人的全部知识条目。
#[tauri::command]
pub fn list_knowledge(state: State<'_, AppState>) -> Result<Vec<KnowledgeItem>, String> {
    list_knowledge_of(&state)
}

/// 列出当前数字人的全部知识条目。
pub fn list_knowledge_of(state: &AppState) -> Result<Vec<KnowledgeItem>, String> {
    let repos = lock(state)?;
    造知识命令(&repos, state).列出知识().map_err(to_string)
}

/// 导入一份资料。
#[tauri::command]
pub fn import_knowledge(
    state: State<'_, AppState>,
    request: ImportKnowledgeRequest,
) -> Result<ImportKnowledgeOutcome, String> {
    import_knowledge_of(&state, request)
}

/// 导入一份资料。
pub fn import_knowledge_of(
    state: &AppState,
    request: ImportKnowledgeRequest,
) -> Result<ImportKnowledgeOutcome, String> {
    let repos = lock(state)?;
    造知识命令(&repos, state)
        .导入知识(request)
        .map_err(to_string)
}

/// 从文件导入一份资料。
#[tauri::command]
pub fn import_knowledge_file(
    state: State<'_, AppState>,
    request: ImportKnowledgeFileRequest,
) -> Result<ImportKnowledgeFileOutcome, String> {
    import_knowledge_file_of(&state, request)
}

/// 从文件导入一份资料。
///
/// 原始文件先落进实例的 `data/assets/knowledge/`，再交给解析层抽正文，
/// 最后走导入流水线——知识条目的来源指向落盘后的资产文件。
pub fn import_knowledge_file_of(
    state: &AppState,
    request: ImportKnowledgeFileRequest,
) -> Result<ImportKnowledgeFileOutcome, String> {
    let repos = lock(state)?;
    造知识命令(&repos, state)
        .导入知识文件(request)
        .map_err(to_string)
}

/// 检索知识。
#[tauri::command]
pub fn search_knowledge(
    state: State<'_, AppState>,
    text: String,
    limit: Option<usize>,
) -> Result<Vec<SearchHit>, String> {
    search_knowledge_of(&state, text, limit)
}

/// 检索知识。
pub fn search_knowledge_of(
    state: &AppState,
    text: String,
    limit: Option<usize>,
) -> Result<Vec<SearchHit>, String> {
    let repos = lock(state)?;
    造知识命令(&repos, state)
        .检索知识(&text, limit)
        .map_err(to_string)
}

/// 删除知识条目。
#[tauri::command]
pub fn delete_knowledge(
    state: State<'_, AppState>,
    knowledge_id: String,
) -> Result<(), String> {
    delete_knowledge_of(&state, knowledge_id)
}

/// 删除知识条目。
pub fn delete_knowledge_of(state: &AppState, knowledge_id: String) -> Result<(), String> {
    let repos = lock(state)?;
    造知识命令(&repos, state)
        .删除知识(&knowledge_id)
        .map_err(to_string)
}

/// 人工裁决待复核条目（L3）。
#[tauri::command]
pub fn review_knowledge(
    state: State<'_, AppState>,
    knowledge_id: String,
    approved: bool,
    editor_id: Option<String>,
) -> Result<KnowledgeItem, String> {
    review_knowledge_of(&state, knowledge_id, approved, editor_id)
}

/// 人工裁决待复核条目（L3）。
pub fn review_knowledge_of(
    state: &AppState,
    knowledge_id: String,
    approved: bool,
    editor_id: Option<String>,
) -> Result<KnowledgeItem, String> {
    let repos = lock(state)?;
    造知识命令(&repos, state)
        .人工裁决(&knowledge_id, approved, editor_id.as_deref())
        .map_err(to_string)
}

/// 重建全文索引。
#[tauri::command]
pub fn reindex_knowledge(state: State<'_, AppState>) -> Result<(), String> {
    reindex_knowledge_of(&state)
}

/// 重建全文索引。
pub fn reindex_knowledge_of(state: &AppState) -> Result<(), String> {
    let repos = lock(state)?;
    造知识命令(&repos, state).重建索引().map_err(to_string)
}

/// 造一个知识命令：挂上向量那路，重排器有就挂上。
///
/// 没有重排器也没关系：没重排的检索照样能用，只是顺序还是融合后的名次。
///
/// **语义判别器与能力配置仓储也挂上**：L2 的开关在这两处读
/// （`docs/kernel.md` §2.7.4）。挂上判别器不等于启用——
/// 还要看设置里的开关与用户这次的勾选。
fn 造知识命令<'a>(仓储: &'a Repos<'a>, state: &'a AppState) -> 知识命令<'a> {
    let 命令 = 知识命令::new(
        &*仓储.knowledge,
        &*仓储.knowledge_search,
        &state.instance.person_id,
        知识资产目录(&state.instance.root),
    )
    .with_embeddings(&*仓储.embeddings, &*state.embedding)
    .with_semantic_judge(&*state.judge)
    .with_settings(&*仓储.settings)
    .挂上事件(&*state.events);

    match state.rerank.as_deref() {
        Some(重排) => 命令.with_rerank(重排),
        None => 命令,
    }
}

/// 锁住知识与检索仓储。
///
/// SQLite 连接是 `Send` 但不是 `Sync`，只能串行访问；重建索引会同时动
/// 条目表与索引表，因此这几把锁一起拿。
struct Repos<'a> {
    knowledge: MutexGuard<'a, OwnedKnowledgeRepository>,
    knowledge_search: MutexGuard<'a, OwnedKnowledgeSearchRepository>,
    embeddings: MutexGuard<'a, OwnedEmbeddingRepository>,
    /// 配置仓储：读 L2 开关与隐私开关。
    settings: MutexGuard<'a, OwnedSettingsRepository>,
}

/// 锁住知识、检索与向量仓储。
fn lock(state: &AppState) -> Result<Repos<'_>, String> {
    let knowledge = state
        .knowledge
        .lock()
        .map_err(|_| "知识仓储不可用".to_string())?;
    let knowledge_search = state
        .knowledge_search
        .lock()
        .map_err(|_| "知识检索仓储不可用".to_string())?;
    let embeddings = state
        .embeddings
        .lock()
        .map_err(|_| "知识向量仓储不可用".to_string())?;
    let settings = state
        .settings
        .lock()
        .map_err(|_| "配置仓储不可用".to_string())?;
    Ok(Repos {
        knowledge,
        knowledge_search,
        embeddings,
        settings,
    })
}

/// 把编排层错误转成前端可读的字符串。
fn to_string<E: std::fmt::Display>(error: E) -> String {
    error.to_string()
}
