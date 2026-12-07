//! 记忆命令：Tauri 适配层。
//!
//! 业务规则在 `vp_application::commands::memory`（`docs/kernel.md` §9）。
//! 这一层只做三件事：取状态、装配依赖、转发。
//!
//! `*_of(&AppState)` 是给测试用的入口：Tauri 的 `State` 没有公开构造方式，
//! 测试没法凭空造一个，只能从 `AppState` 里取。

use tauri::State;
use vp_application::commands::memory::记忆命令;
use vp_application::commands::memory_extract::记忆提取命令;
use vp_domain::memory::{MemoryEvent, MemoryItem, MemorySource};

use crate::AppState;

/// 记忆候选与冲突是前后端之间的词汇——原路径继续可用。
pub use vp_application::commands::memory::{MemoryConflictDto, ProposeMemoryRequest};

/// 提取出的记忆候选：前后端之间的词汇。
pub use vp_application::commands::memory_extract::ExtractedMemoryCandidate;

/// 列出当前数字人的全部记忆。
#[tauri::command]
pub fn list_memories(state: State<'_, AppState>) -> Result<Vec<MemoryItem>, String> {
    list_memories_of(&state)
}

/// 列出当前数字人的全部记忆。
pub fn list_memories_of(state: &AppState) -> Result<Vec<MemoryItem>, String> {
    let 仓储 = state.memory.lock().map_err(|_| "记忆仓储不可用".to_string())?;
    记忆命令::new(&*仓储, &state.instance.person_id)
        .列出记忆()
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
    let 仓储 = state.memory.lock().map_err(|_| "记忆仓储不可用".to_string())?;
    记忆命令::new(&*仓储, &state.instance.person_id)
        .提议记忆(request)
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
    let 仓储 = state.memory.lock().map_err(|_| "记忆仓储不可用".to_string())?;
    记忆命令::new(&*仓储, &state.instance.person_id)
        .确认记忆(&memory_id, confirmed_by.as_deref())
        .map_err(to_string)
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
    let 仓储 = state.memory.lock().map_err(|_| "记忆仓储不可用".to_string())?;
    记忆命令::new(&*仓储, &state.instance.person_id)
        .拒绝记忆(&memory_id, actor.as_deref())
        .map_err(to_string)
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
    let 仓储 = state.memory.lock().map_err(|_| "记忆仓储不可用".to_string())?;
    记忆命令::new(&*仓储, &state.instance.person_id)
        .修订记忆(&memory_id, &content, actor.as_deref())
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
    let 仓储 = state.memory.lock().map_err(|_| "记忆仓储不可用".to_string())?;
    记忆命令::new(&*仓储, &state.instance.person_id)
        .失效记忆(&memory_id, actor.as_deref())
        .map_err(to_string)
}

/// 删除一条记忆。
///
/// 删除落在「已失效」状态上并留一条删除事件，条目行留着——
/// 硬删会把记忆事件与来源级联清掉，留不下「谁在什么时候删的」。
#[tauri::command]
pub fn delete_memory(
    state: State<'_, AppState>,
    memory_id: String,
    actor: Option<String>,
) -> Result<MemoryItem, String> {
    delete_memory_of(&state, memory_id, actor)
}

/// 删除一条记忆。
pub fn delete_memory_of(
    state: &AppState,
    memory_id: String,
    actor: Option<String>,
) -> Result<MemoryItem, String> {
    let 仓储 = state.memory.lock().map_err(|_| "记忆仓储不可用".to_string())?;
    记忆命令::new(&*仓储, &state.instance.person_id)
        .删除记忆(&memory_id, actor.as_deref())
        .map_err(to_string)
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
    let 仓储 = state.memory.lock().map_err(|_| "记忆仓储不可用".to_string())?;
    记忆命令::new(&*仓储, &state.instance.person_id)
        .合并记忆(&memory_id, &into_id, actor.as_deref())
        .map_err(to_string)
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
    let 仓储 = state.memory.lock().map_err(|_| "记忆仓储不可用".to_string())?;
    记忆命令::new(&*仓储, &state.instance.person_id)
        .检出冲突()
        .map_err(to_string)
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
    let 仓储 = state.memory.lock().map_err(|_| "记忆仓储不可用".to_string())?;
    记忆命令::new(&*仓储, &state.instance.person_id)
        .裁决冲突(&keep_id, &drop_id, actor.as_deref())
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
    let 仓储 = state.memory.lock().map_err(|_| "记忆仓储不可用".to_string())?;
    记忆命令::new(&*仓储, &state.instance.person_id)
        .读取事件(&memory_id)
        .map_err(to_string)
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
    let 仓储 = state.memory.lock().map_err(|_| "记忆仓储不可用".to_string())?;
    记忆命令::new(&*仓储, &state.instance.person_id)
        .读取来源(&memory_id)
        .map_err(to_string)
}

/// 从会话提取记忆候选。
///
/// 依据 `docs/kernel.md` §2.2.5：自动提取只产出**待确认**候选，
/// 进长期记忆仍然要人在记忆页上点「确认」。
#[tauri::command]
pub fn extract_memory_candidates(
    state: State<'_, AppState>,
    conversation_id: String,
) -> Result<Vec<ExtractedMemoryCandidate>, String> {
    extract_memory_candidates_of(&state, conversation_id)
}

/// 从会话提取记忆候选。
pub fn extract_memory_candidates_of(
    state: &AppState,
    conversation_id: String,
) -> Result<Vec<ExtractedMemoryCandidate>, String> {
    // 会话仓储先锁、记忆仓储后锁：全局按这个顺序取锁，不会互相等。
    let 会话仓储 = state
        .conversations
        .lock()
        .map_err(|_| "会话仓储不可用".to_string())?;
    let 记忆仓储 = state.memory.lock().map_err(|_| "记忆仓储不可用".to_string())?;
    记忆提取命令::new(&*会话仓储, &*记忆仓储, &state.instance.person_id)
        .从会话提取(&conversation_id)
        .map_err(to_string)
}

/// 把错误转成前端可读的字符串。
fn to_string<E: std::fmt::Display>(error: E) -> String {
    error.to_string()
}
