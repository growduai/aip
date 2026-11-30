//! 知识命令：把前端意图翻译成编排层调用。
//!
//! 知识相关的 JSON 字段沿用领域模型的 snake_case，
//! 与 `vp_domain::knowledge` 的序列化结果逐字对应。
//!
//! 每个命令分两层：带 `#[tauri::command]` 的薄壳只负责取状态，
//! 真正的逻辑在 `*_of(&AppState)` 里——后者可以被测试直接调用
//! （Tauri 的 `State` 没有公开构造方式）。

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tauri::State;
use vp_application::services::knowledge::{DocumentImportRequest, KnowledgeService};
use vp_domain::knowledge::{KnowledgeItem, SearchHit, Sensitivity, VerificationOutcome};
use vp_knowledge_runtime::parser::DocumentFormat;
use vp_knowledge_runtime::ImportRequest;
use vp_storage::repository::{
    OwnedEmbeddingRepository, OwnedKnowledgeRepository, OwnedKnowledgeSearchRepository,
};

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
    /// 向量没建成的说明。
    ///
    /// 导入本身是成功的，知识也在库里；只是检索少了一条向量那路。
    /// 这一栏写清楚，别让用户以为「全都好了」。
    pub vector_warning: Option<String>,
}

/// 文件导入请求（来自前端）。
#[derive(Debug, Clone, Deserialize)]
pub struct ImportKnowledgeFileRequest {
    /// 原始文件名（含扩展名）。
    pub file_name: String,
    /// 文件内容的 base64 编码。
    pub content_base64: String,
    /// 分类。
    #[serde(rename = "type")]
    pub knowledge_type: String,
    /// 显式标题；不给就自动识别。
    #[serde(default)]
    pub title: Option<String>,
    /// 来源位置；不给就指向落盘后的资产文件。
    #[serde(default)]
    pub source_uri: Option<String>,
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

/// 文件导入结果。
#[derive(Debug, Clone, Serialize)]
pub struct ImportKnowledgeFileOutcome {
    /// 落库后的条目。
    pub item: KnowledgeItem,
    /// 切出的片段数。
    pub chunk_count: usize,
    /// 本次核验的结论。
    pub verification: VerificationOutcome,
    /// 识别出的文档格式。
    pub format: String,
    /// 自动识别出的标题。
    pub detected_title: Option<String>,
    /// 向量没建成的说明（见 `ImportKnowledgeOutcome`）。
    pub vector_warning: Option<String>,
}

/// 列出当前数字人的全部知识条目。
#[tauri::command]
pub fn list_knowledge(state: State<'_, AppState>) -> Result<Vec<KnowledgeItem>, String> {
    list_knowledge_of(&state)
}

/// 列出当前数字人的全部知识条目。
pub fn list_knowledge_of(state: &AppState) -> Result<Vec<KnowledgeItem>, String> {
    let repos = lock(state)?;
    let service = KnowledgeService::new(&*repos.knowledge, &*repos.knowledge_search)
        .with_embeddings(&*repos.embeddings, &*state.embedding);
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
    let service = KnowledgeService::new(&*repos.knowledge, &*repos.knowledge_search)
        .with_embeddings(&*repos.embeddings, &*state.embedding);
    let person_id = state.instance.person_id.clone();

    let outcome = service
        .import(ImportRequest {
            person_id: person_id.clone(),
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

    // 顺带把向量建上：建不上不算导入失败，但要把原因说清楚。
    let vector_warning = service
        .索引向量(&person_id, &outcome.item.knowledge_id)
        .err()
        .map(|错误| format!("向量索引没建成，检索少了一条向量那路：{错误}"));

    Ok(ImportKnowledgeOutcome {
        chunk_count: outcome.chunks.len(),
        item: outcome.item,
        verification: outcome.verification,
        vector_warning,
    })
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
    let format = DocumentFormat::from_file_name(&request.file_name)
        .ok_or_else(|| format!("识别不出文件格式：{}", request.file_name))?;
    let bytes = BASE64
        .decode(request.content_base64.as_bytes())
        .map_err(|e| format!("文件内容不是合法的 base64：{e}"))?;

    let 资产路径 = 存入资产(state, &request.file_name, format, &bytes)?;
    let source_uri = request
        .source_uri
        .unwrap_or_else(|| format!("file://{}", 资产路径.display()));

    let repos = lock(state)?;
    let service = KnowledgeService::new(&*repos.knowledge, &*repos.knowledge_search)
        .with_embeddings(&*repos.embeddings, &*state.embedding);
    let person_id = state.instance.person_id.clone();

    let 结局 = service
        .import_document(DocumentImportRequest {
            person_id: person_id.clone(),
            file_name: request.file_name,
            bytes,
            source_uri,
            knowledge_type: request.knowledge_type,
            title: request.title,
            sensitivity: request.sensitivity,
            valid_from: request.valid_from,
            valid_until: request.valid_until,
            needs_human: request.needs_human,
        })
        .map_err(to_string)?;

    // 顺带把向量建上：建不上不算导入失败，但要把原因说清楚。
    let vector_warning = service
        .索引向量(&person_id, &结局.outcome.item.knowledge_id)
        .err()
        .map(|错误| format!("向量索引没建成，检索少了一条向量那路：{错误}"));

    Ok(ImportKnowledgeFileOutcome {
        chunk_count: 结局.outcome.chunks.len(),
        item: 结局.outcome.item,
        verification: 结局.outcome.verification,
        format: 结局.format.as_str().to_string(),
        detected_title: 结局.detected_title,
        vector_warning,
    })
}

/// 把原始文件存进实例的知识资产目录。
fn 存入资产(
    state: &AppState,
    file_name: &str,
    format: DocumentFormat,
    bytes: &[u8],
) -> Result<std::path::PathBuf, String> {
    let 目录 = state
        .instance
        .root
        .join("data")
        .join("assets")
        .join("knowledge");
    std::fs::create_dir_all(&目录).map_err(|e| format!("创建知识资产目录失败：{e}"))?;

    let 名字 = format!(
        "{}-{}.{}",
        uuid::Uuid::new_v4(),
        安全文件名(file_name),
        format.extension()
    );
    let 路径 = 目录.join(名字);
    std::fs::write(&路径, bytes).map_err(|e| format!("写入知识资产失败：{e}"))?;
    Ok(路径)
}

/// 生成安全的资产文件名主体：去掉目录与危险字符，去掉扩展名。
fn 安全文件名(file_name: &str) -> String {
    let 原名 = file_name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(file_name)
        .trim();
    let 去扩展名 = match 原名.rfind('.') {
        Some(位置) if 位置 > 0 => &原名[..位置],
        _ => 原名,
    };
    let 干净: String = 去扩展名
        .chars()
        .filter(|c| !c.is_control() && !("\\/:\"*?<>|".contains(*c)))
        .collect();
    let 干净 = 干净.trim();
    if 干净.is_empty() {
        "导入".to_string()
    } else {
        干净.to_string()
    }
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
    let service = KnowledgeService::new(&*repos.knowledge, &*repos.knowledge_search)
        .with_embeddings(&*repos.embeddings, &*state.embedding);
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
    let service = KnowledgeService::new(&*repos.knowledge, &*repos.knowledge_search)
        .with_embeddings(&*repos.embeddings, &*state.embedding);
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
    let service = KnowledgeService::new(&*repos.knowledge, &*repos.knowledge_search)
        .with_embeddings(&*repos.embeddings, &*state.embedding);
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
    let service = KnowledgeService::new(&*repos.knowledge, &*repos.knowledge_search)
        .with_embeddings(&*repos.embeddings, &*state.embedding);
    let person_id = state.instance.person_id.clone();
    service.reindex(&person_id).map_err(to_string)?;
    // 全文索引重建了，向量也得跟着重建：换了嵌入模型或维度就变了。
    service.重建向量(&person_id).map_err(to_string)?;
    Ok(())
}

/// 锁住知识与检索仓储。
///
/// SQLite 连接是 `Send` 但不是 `Sync`，只能串行访问；重建索引会同时动
/// 条目表与索引表，因此两把锁一起拿。
struct Repos<'a> {
    knowledge: std::sync::MutexGuard<'a, OwnedKnowledgeRepository>,
    knowledge_search: std::sync::MutexGuard<'a, OwnedKnowledgeSearchRepository>,
    embeddings: std::sync::MutexGuard<'a, OwnedEmbeddingRepository>,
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
    let embeddings = state
        .embeddings
        .lock()
        .map_err(|_| "知识向量仓储不可用".to_string())?;
    Ok(Repos {
        knowledge,
        knowledge_search,
        embeddings,
    })
}

/// 把编排层错误转成前端可读的字符串。
fn to_string<E: std::fmt::Display>(error: E) -> String {
    error.to_string()
}
