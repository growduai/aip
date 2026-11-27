//! 记忆命令：把前端意图翻译成编排层调用。
//!
//! 记忆相关的 JSON 字段沿用领域模型的 snake_case。
//!
//! 写入长期记忆必须带确认人（`kernel.md` §2.2.5）：
//! 确认命令拿不到确认人就会失败，前端也不该把这条路走通。
//!
//! 每个命令分两层：带 `#[tauri::command]` 的薄壳只负责取状态，
//! 真正的逻辑在 `*_of(&AppState)` 里——后者可以被测试直接调用
//! （Tauri 的 `State` 没有公开构造方式）。

use serde::{Deserialize, Serialize};
use tauri::State;
use vp_application::services::memory::MemoryService;
use vp_domain::memory::{MemoryEvent, MemoryItem, MemoryKind, MemorySource};
use vp_domain::ports::MemoryRepository;
use vp_memory_runtime::{MemoryProposal, MemoryTriage};
use vp_storage::repository::OwnedMemoryRepository;

use crate::AppState;

/// 默认操作人：本地用户在界面上做的动作。
const DEFAULT_ACTOR: &str = "user";

/// 记忆候选请求（来自前端）。
#[derive(Debug, Clone, Deserialize)]
pub struct ProposeMemoryRequest {
    /// 记忆类型（六类之一）。
    #[serde(rename = "type")]
    pub memory_type: MemoryKind,
    /// 记忆内容。
    pub content: String,
    /// 提取时给出的置信度。
    #[serde(default)]
    pub confidence: Option<f64>,
    /// 分类结果：`experience` 进记忆，`external_fact` 走知识库。
    #[serde(default)]
    pub triage: MemoryTriage,
    /// 来源类别。
    pub source_kind: String,
    /// 来源内的具体指向。
    #[serde(default)]
    pub source_reference: Option<String>,
}

/// 记忆冲突候选（前端展示用）。
#[derive(Debug, Clone, Serialize)]
pub struct MemoryConflictDto {
    /// 左侧记忆。
    pub left: MemoryItem,
    /// 右侧记忆。
    pub right: MemoryItem,
    /// 冲突种类：`polarity` 或 `value`。
    pub kind: String,
    /// 相似度。
    pub similarity: f64,
    /// 为什么判为冲突。
    pub note: String,
}

/// 列出当前数字人的全部记忆。
#[tauri::command]
pub fn list_memories(state: State<'_, AppState>) -> Result<Vec<MemoryItem>, String> {
    list_memories_of(&state)
}

/// 列出当前数字人的全部记忆。
pub fn list_memories_of(state: &AppState) -> Result<Vec<MemoryItem>, String> {
    let memory = lock(state)?;
    let service = MemoryService::new(&*memory);
    let person_id = state.instance.person_id.clone();

    service
        .list(&person_id, &Default::default())
        .map_err(to_string)
}

/// 生成记忆候选。
#[tauri::command]
pub fn propose_memory(
    state: State<'_, AppState>,
    request: ProposeMemoryRequest,
) -> Result<MemoryItem, String> {
    propose_memory_of(&state, request)
}

/// 生成记忆候选。
pub fn propose_memory_of(
    state: &AppState,
    request: ProposeMemoryRequest,
) -> Result<MemoryItem, String> {
    let memory = lock(state)?;
    let service = MemoryService::new(&*memory);
    let person_id = state.instance.person_id.clone();

    service
        .propose(MemoryProposal {
            person_id,
            memory_type: request.memory_type,
            content: request.content,
            confidence: request.confidence,
            triage: request.triage,
            source: MemorySource {
                source_id: String::new(),
                memory_id: String::new(),
                kind: request.source_kind,
                reference: request.source_reference,
                occurred_at: None,
            },
        })
        .map_err(to_string)
}

/// 人工确认记忆，写入长期记忆。
#[tauri::command]
pub fn confirm_memory(
    state: State<'_, AppState>,
    memory_id: String,
    confirmed_by: Option<String>,
) -> Result<MemoryItem, String> {
    confirm_memory_of(&state, memory_id, confirmed_by)
}

/// 人工确认记忆，写入长期记忆。
pub fn confirm_memory_of(
    state: &AppState,
    memory_id: String,
    confirmed_by: Option<String>,
) -> Result<MemoryItem, String> {
    let memory = lock(state)?;
    let service = MemoryService::new(&*memory);
    let confirmer = confirmed_by.unwrap_or_else(|| DEFAULT_ACTOR.to_string());
    service.confirm(&memory_id, &confirmer).map_err(to_string)
}

/// 拒绝记忆候选。
#[tauri::command]
pub fn reject_memory(
    state: State<'_, AppState>,
    memory_id: String,
    actor: Option<String>,
) -> Result<(), String> {
    reject_memory_of(&state, memory_id, actor)
}

/// 拒绝记忆候选。
pub fn reject_memory_of(
    state: &AppState,
    memory_id: String,
    actor: Option<String>,
) -> Result<(), String> {
    let memory = lock(state)?;
    let service = MemoryService::new(&*memory);
    let actor = actor.unwrap_or_else(|| DEFAULT_ACTOR.to_string());
    service.reject(&memory_id, &actor).map_err(to_string)
}

/// 修订记忆内容。
#[tauri::command]
pub fn revise_memory(
    state: State<'_, AppState>,
    memory_id: String,
    content: String,
    actor: Option<String>,
) -> Result<MemoryItem, String> {
    revise_memory_of(&state, memory_id, content, actor)
}

/// 修订记忆内容。
pub fn revise_memory_of(
    state: &AppState,
    memory_id: String,
    content: String,
    actor: Option<String>,
) -> Result<MemoryItem, String> {
    let memory = lock(state)?;
    let service = MemoryService::new(&*memory);
    let actor = actor.unwrap_or_else(|| DEFAULT_ACTOR.to_string());
    service
        .revise(&memory_id, &content, &actor)
        .map_err(to_string)
}

/// 标记记忆失效。
#[tauri::command]
pub fn expire_memory(
    state: State<'_, AppState>,
    memory_id: String,
    actor: Option<String>,
) -> Result<(), String> {
    expire_memory_of(&state, memory_id, actor)
}

/// 标记记忆失效。
pub fn expire_memory_of(
    state: &AppState,
    memory_id: String,
    actor: Option<String>,
) -> Result<(), String> {
    let memory = lock(state)?;
    let service = MemoryService::new(&*memory);
    let actor = actor.unwrap_or_else(|| DEFAULT_ACTOR.to_string());
    service.expire(&memory_id, &actor).map_err(to_string)
}

/// 合并记忆：把一条记忆标记为被另一条取代。
#[tauri::command]
pub fn merge_memory(
    state: State<'_, AppState>,
    memory_id: String,
    into_id: String,
    actor: Option<String>,
) -> Result<(), String> {
    merge_memory_of(&state, memory_id, into_id, actor)
}

/// 合并记忆：把一条记忆标记为被另一条取代。
pub fn merge_memory_of(
    state: &AppState,
    memory_id: String,
    into_id: String,
    actor: Option<String>,
) -> Result<(), String> {
    let memory = lock(state)?;
    let service = MemoryService::new(&*memory);
    let actor = actor.unwrap_or_else(|| DEFAULT_ACTOR.to_string());
    service.merge(&memory_id, &into_id, &actor).map_err(to_string)
}

/// 找出互相矛盾的记忆候选对。
#[tauri::command]
pub fn detect_memory_conflicts(state: State<'_, AppState>) -> Result<Vec<MemoryConflictDto>, String> {
    detect_memory_conflicts_of(&state)
}

/// 找出互相矛盾的记忆候选对。
///
/// 只做召回：冲突判定权归人，系统不自动改写也不自动删除任何记忆。
pub fn detect_memory_conflicts_of(state: &AppState) -> Result<Vec<MemoryConflictDto>, String> {
    let memory = lock(state)?;
    let service = MemoryService::new(&*memory);
    let person_id = state.instance.person_id.clone();

    let 冲突 = service.detect_conflicts(&person_id).map_err(to_string)?;
    let mut 结果 = Vec::with_capacity(冲突.len());
    for 命中 in 冲突 {
        let 左边 = memory
            .load_item(&命中.left_id)
            .map_err(to_string)?
            .ok_or_else(|| format!("找不到记忆：{}", 命中.left_id))?;
        let 右边 = memory
            .load_item(&命中.right_id)
            .map_err(to_string)?
            .ok_or_else(|| format!("找不到记忆：{}", 命中.right_id))?;
        结果.push(MemoryConflictDto {
            left: 左边,
            right: 右边,
            kind: 命中.kind.as_str().to_string(),
            similarity: 命中.similarity,
            note: 命中.note,
        });
    }
    Ok(结果)
}

/// 裁决一对冲突：保留 keep_id，处置另一条。
#[tauri::command]
pub fn resolve_memory_conflict(
    state: State<'_, AppState>,
    keep_id: String,
    drop_id: String,
    actor: Option<String>,
) -> Result<(), String> {
    resolve_memory_conflict_of(&state, keep_id, drop_id, actor)
}

/// 裁决一对冲突：保留 keep_id，处置另一条。
pub fn resolve_memory_conflict_of(
    state: &AppState,
    keep_id: String,
    drop_id: String,
    actor: Option<String>,
) -> Result<(), String> {
    let memory = lock(state)?;
    let service = MemoryService::new(&*memory);
    let actor = actor.unwrap_or_else(|| DEFAULT_ACTOR.to_string());
    service
        .resolve_conflict(&keep_id, &drop_id, &actor)
        .map_err(to_string)
}

/// 读取记忆事件。
#[tauri::command]
pub fn list_memory_events(
    state: State<'_, AppState>,
    memory_id: String,
) -> Result<Vec<MemoryEvent>, String> {
    list_memory_events_of(&state, memory_id)
}

/// 读取记忆事件。
pub fn list_memory_events_of(
    state: &AppState,
    memory_id: String,
) -> Result<Vec<MemoryEvent>, String> {
    let memory = lock(state)?;
    let service = MemoryService::new(&*memory);
    service.events(&memory_id).map_err(to_string)
}

/// 读取记忆来源。
#[tauri::command]
pub fn list_memory_sources(
    state: State<'_, AppState>,
    memory_id: String,
) -> Result<Vec<MemorySource>, String> {
    list_memory_sources_of(&state, memory_id)
}

/// 读取记忆来源。
pub fn list_memory_sources_of(
    state: &AppState,
    memory_id: String,
) -> Result<Vec<MemorySource>, String> {
    let memory = lock(state)?;
    let service = MemoryService::new(&*memory);
    service.sources(&memory_id).map_err(to_string)
}

/// 锁住记忆仓储。
fn lock(state: &AppState) -> Result<std::sync::MutexGuard<'_, OwnedMemoryRepository>, String> {
    state
        .memory
        .lock()
        .map_err(|_| "记忆仓储不可用".to_string())
}

/// 把编排层错误转成前端可读的字符串。
fn to_string<E: std::fmt::Display>(error: E) -> String {
    error.to_string()
}
