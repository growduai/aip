//! 知识运行时。
//!
//! 依据 `kernel.md` §2.7.1：导入流程是「文件导入 → 解析 → 提取 → 清洗 → 切块
//! → 元数据 → 索引 → 入库 → 检索和引用」。
//!
//! 运行时只依赖 `vp_domain::ports` 里的仓储接口，不接触具体存储实现
//! （`kernel.md` §8.1 约束 3）。语义核验（L2）默认关闭：核验属于后台批量处理，
//! 默认开启会在用户不知情时把本地资料发往远程（`kernel.md` §2.7.4）。

use chrono::{DateTime, Utc};
use vp_domain::knowledge::{
    verify, KnowledgeChunk, KnowledgeFilter, KnowledgeItem, KnowledgeItemError, KnowledgeLifecycle,
    KnowledgeSource, KnowledgeTransitionError, SearchHit, SearchQuery, SemanticOutcome,
    Sensitivity, VerificationOutcome,
};
use vp_domain::ports::{KnowledgeRepository, KnowledgeSearchRepository, RepositoryError};

use crate::checks::{deterministic_checks, structural_checks, SourceDigest};
use crate::chunk::{chunk_text, ChunkOptions, TextChunk};
use crate::text::clean_text;

/// 知识运行时错误。
#[derive(Debug, thiserror::Error)]
pub enum KnowledgeError {
    #[error("仓储错误：{0}")]
    Repository(#[from] RepositoryError),

    #[error("知识条目参数不合法：{0}")]
    InvalidItem(#[from] KnowledgeItemError),

    #[error("生命周期流转失败：{0}")]
    Transition(#[from] KnowledgeTransitionError),

    #[error("导入内容为空")]
    EmptyContent,
}

/// 导入请求。
#[derive(Debug, Clone)]
pub struct ImportRequest {
    /// 归属的数字人。
    pub person_id: String,
    /// 条目标识；不给就由运行时生成。
    pub knowledge_id: Option<String>,
    /// 标题。
    pub title: String,
    /// 类型。
    pub knowledge_type: String,
    /// 正文原文。
    pub content: String,
    /// 来源位置。
    pub source_uri: String,
    /// 来源内的具体定位。
    pub source_locator: Option<String>,
    /// 敏感级别：高的条目必须人工裁决。
    pub sensitivity: Sensitivity,
    /// 生效时间。
    pub valid_from: Option<DateTime<Utc>>,
    /// 失效时间。
    pub valid_until: Option<DateTime<Utc>>,
    /// 显式要求人工裁决（抽样复核、用户指定）。
    pub needs_human: Option<bool>,
}

/// 导入结果。
#[derive(Debug, Clone)]
pub struct ImportOutcome {
    /// 落库后的条目（已写入核验结论）。
    pub item: KnowledgeItem,
    /// 切出的片段。
    pub chunks: Vec<KnowledgeChunk>,
    /// 本次核验的结论。
    pub verification: VerificationOutcome,
}

/// 知识运行时。
pub struct KnowledgeRuntime<'a> {
    repo: &'a dyn KnowledgeRepository,
    search: &'a dyn KnowledgeSearchRepository,
    options: ChunkOptions,
}

impl<'a> KnowledgeRuntime<'a> {
    /// 使用默认切块参数。
    pub fn new(
        repo: &'a dyn KnowledgeRepository,
        search: &'a dyn KnowledgeSearchRepository,
    ) -> Self {
        Self {
            repo,
            search,
            options: ChunkOptions::default(),
        }
    }

    /// 使用自定义切块参数。
    pub fn with_options(
        repo: &'a dyn KnowledgeRepository,
        search: &'a dyn KnowledgeSearchRepository,
        options: ChunkOptions,
    ) -> Self {
        Self {
            repo,
            search,
            options,
        }
    }

    /// 导入一份资料。
    ///
    /// 语义核验（L2）默认不启用。
    pub fn import(&self, request: ImportRequest) -> Result<ImportOutcome, KnowledgeError> {
        self.import_inner(request, None)
    }

    /// 导入一份资料，并带上外部给出的语义核验结论。
    ///
    /// 结论由调用方提供：运行时自己不发模型请求，本地资料不外传。
    pub fn import_with_semantic(
        &self,
        request: ImportRequest,
        semantic: Option<SemanticOutcome>,
    ) -> Result<ImportOutcome, KnowledgeError> {
        self.import_inner(request, semantic)
    }

    /// 检索知识。
    ///
    /// 默认只取生效且核验通过的条目。
    pub fn retrieve(
        &self,
        person_id: &str,
        text: &str,
        limit: usize,
    ) -> Result<Vec<SearchHit>, KnowledgeError> {
        let query = SearchQuery::for_retrieval(person_id, text).with_limit(limit);
        Ok(self.search.search(&query)?)
    }

    /// 重建某个数字人的全文索引。
    pub fn reindex(&self, person_id: &str) -> Result<(), KnowledgeError> {
        self.search.rebuild_index(person_id)?;
        Ok(())
    }

    /// 导入的主流程。
    fn import_inner(
        &self,
        request: ImportRequest,
        semantic: Option<SemanticOutcome>,
    ) -> Result<ImportOutcome, KnowledgeError> {
        // 1. 清洗。
        let cleaned = clean_text(&request.content);
        if cleaned.trim().is_empty() {
            return Err(KnowledgeError::EmptyContent);
        }

        // 2. 切块。
        let text_chunks = chunk_text(&cleaned, &self.options);
        if text_chunks.is_empty() {
            return Err(KnowledgeError::EmptyContent);
        }

        // 3. 元数据与条目。
        let knowledge_id = request
            .knowledge_id
            .clone()
            .unwrap_or_else(|| format!("k-{}", uuid::Uuid::new_v4()));
        let digest = SourceDigest::of(&cleaned);

        let mut item = KnowledgeItem::new(
            request.person_id.clone(),
            knowledge_id.clone(),
            request.title.clone(),
            request.knowledge_type.clone(),
            cleaned.clone(),
            request.source_uri.clone(),
        )?;
        item.source_locator = request.source_locator.clone();
        item.source_sha256 = Some(digest.as_str().to_string());
        item.sensitivity = request.sensitivity;
        item.valid_from = request.valid_from;
        item.valid_until = request.valid_until;

        let chunks = build_chunks(&knowledge_id, &text_chunks)?;

        // 4. 入库：先以候选态落库，核验通过后才改判。
        self.repo.save_item(&item)?;
        self.repo.save_chunks(&chunks)?;
        self.repo.save_source(&KnowledgeSource::new(
            format!("{knowledge_id}:source"),
            knowledge_id.clone(),
            request.source_uri.clone(),
            request.source_locator.clone(),
            Some(request.title.clone()),
            Some(digest.as_str().to_string()),
        ))?;

        // 5. 核验。
        item.transition_to(KnowledgeLifecycle::Validating)?;

        let existing = self
            .repo
            .list_items(&request.person_id, &KnowledgeFilter::new())?;
        let deterministic = deterministic_checks(&cleaned, &text_chunks, Some(&digest));
        let structural = structural_checks(&item, &existing);
        let needs_human = request.needs_human.unwrap_or(false) || item.requires_human_review();

        let verification = verify(&deterministic, &structural, semantic, needs_human);
        item.apply_verification(&verification)?;
        self.repo.save_item(&item)?;

        // 6. 索引。
        self.search.rebuild_index(&request.person_id)?;

        Ok(ImportOutcome {
            item,
            chunks,
            verification,
        })
    }
}

/// 把文本片段转成知识切片。
fn build_chunks(
    knowledge_id: &str,
    text_chunks: &[TextChunk],
) -> Result<Vec<KnowledgeChunk>, KnowledgeError> {
    let mut chunks = Vec::with_capacity(text_chunks.len());
    for chunk in text_chunks {
        chunks.push(KnowledgeChunk::new(
            format!("{knowledge_id}:{}", chunk.seq),
            knowledge_id,
            chunk.seq,
            chunk.content.clone(),
            Some(chunk.start_offset),
            Some(chunk.end_offset),
        )?);
    }
    Ok(chunks)
}
