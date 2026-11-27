//! 知识命令：把前端意图翻译成编排层调用。
//!
//! 知识相关的 JSON 字段沿用领域模型的 snake_case，
//! 与 `vp_domain::knowledge` 的序列化结果逐字对应。
//!
//! 每个命令分两层：带 `#[tauri::command]` 的薄壳只负责取状态，
//! 真正的逻辑在 `*_of(&AppState)` 里——后者可以被测试直接调用
//! （Tauri 的 `State` 没有公开构造方式）。

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tauri::State;
use vp_application::services::knowledge::KnowledgeService;
use vp_domain::knowledge::{KnowledgeItem, SearchHit, Sensitivity, VerificationOutcome};
use vp_knowledge_runtime::ImportRequest;
use vp_storage::repository::{OwnedKnowledgeRepository, OwnedKnowledgeSearchRepository};

use crate::AppState;

/// 知识导入请求（来自前端）。
#[derive(Debug, Clone, Deserialize)]
pub struct ImportKnowledgeRequest {
    /// 标题。
    pub title: String,
    /// 类型。
    #[serde(rename = "type")]
    pub knowledge_type: String,
    /// 正文。
    pub content: String,
    /// 来源位置。
    pub source_uri: String,
    /// 来源内的具体定位。
    #[serde(default)]
    pub source_locator: Option<String>,
    /// 敏感级别：`normal` 或 `high`。
    #[serde(default)]
    pub sensitivity: Sensitivity,
    /// 生效时间。
    #[serde(default)]
    pub valid_from: Option<DateTime<Utc>>,
    /// 失效时间。
    #[serde(default)]
    pub valid_until: Option<DateTime<Utc>>,
    /// 显式要求人工复核。
    #[serde(default)]
    pub needs_human: Option<bool>,
}

/// 导入结果：条目、切片与核验结论。
#[derive(Debug, Clone, Serialize)]
pub struct ImportKnowledgeOutcome {
    /// 落库后的条目。
    pub item: KnowledgeItem,
    /// 切出的片段数。
    pub chunk_count: usize,
    /// 本次核验的结论。
    pub verification: VerificationOutcome,
}

/// 列出当前数字人的全部知识条目。
#[tauri::command]
pub fn list_knowledge(state: State<'_, AppState>) -> Result<Vec<KnowledgeItem>, String> {
    list_knowledge_of(&state)
}

/// 列出当前数字人的全部知识条目。
pub fn list_knowledge_of(state: &AppState) -> Result<Vec<KnowledgeItem>, String> {
    let repos = lock(state)?;
    let service = KnowledgeService::new(&*repos.knowledge, &*repos.knowledge_search);
    let person_id = state.instance.person_id.clone();

    service
        .list(&person_id, &Default::default())
        .map_err(to_string)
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
    let service = KnowledgeService::new(&*repos.knowledge, &*repos.knowledge_search);
    let person_id = state.instance.person_id.clone();

    let outcome = service
        .import(ImportRequest {
            person_id,
            knowledge_id: None,
            title: request.title,
            knowledge_type: request.knowledge_type,
            content: request.content,
            source_uri: request.source_uri,
            source_locator: request.source_locator,
            sensitivity: request.sensitivity,
            valid_from: request.valid_from,
            valid_until: request.valid_until,
            needs_human: request.needs_human,
        })
        .map_err(to_string)?;

    Ok(ImportKnowledgeOutcome {
        chunk_count: outcome.chunks.len(),
        item: outcome.item,
        verification: outcome.verification,
    })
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
    let service = KnowledgeService::new(&*repos.knowledge, &*repos.knowledge_search);
    let person_id = state.instance.person_id.clone();

    service
        .retrieve(&person_id, &text, limit.unwrap_or(10))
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
    let service = KnowledgeService::new(&*repos.knowledge, &*repos.knowledge_search);
    service.remove(&knowledge_id).map_err(to_string)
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
    let service = KnowledgeService::new(&*repos.knowledge, &*repos.knowledge_search);
    let editor = editor_id.unwrap_or_else(|| "user".to_string());
    service
        .human_review(&knowledge_id, approved, &editor)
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
    let service = KnowledgeService::new(&*repos.knowledge, &*repos.knowledge_search);
    let person_id = state.instance.person_id.clone();
    service.reindex(&person_id).map_err(to_string)
}

/// 锁住知识与检索仓储。
///
/// SQLite 连接是 `Send` 但不是 `Sync`，只能串行访问；重建索引会同时动
/// 条目表与索引表，因此两把锁一起拿。
struct Repos<'a> {
    knowledge: std::sync::MutexGuard<'a, OwnedKnowledgeRepository>,
    knowledge_search: std::sync::MutexGuard<'a, OwnedKnowledgeSearchRepository>,
}

fn lock(state: &AppState) -> Result<Repos<'_>, String> {
    let knowledge = state
        .knowledge
        .lock()
        .map_err(|_| "知识仓储不可用".to_string())?;
    let knowledge_search = state
        .knowledge_search
        .lock()
        .map_err(|_| "知识检索仓储不可用".to_string())?;
    Ok(Repos {
        knowledge,
        knowledge_search,
    })
}

/// 把编排层错误转成前端可读的字符串。
fn to_string<E: std::fmt::Display>(error: E) -> String {
    error.to_string()
}
