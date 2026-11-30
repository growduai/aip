//! 知识编排服务。
//!
//! 应用层通过仓储接口协调知识的导入、检索与治理，
//! 并**不直接依赖具体存储实现**（`kernel.md` §8.1 约束 3）。

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use vp_domain::knowledge::{
    EmbeddingRecord, KnowledgeFilter, KnowledgeItem, KnowledgeItemError, SearchHit, Sensitivity,
};
use vp_domain::ports::{
    EmbeddingRepository, KnowledgeRepository, KnowledgeSearchRepository, RepositoryError,
};
use vp_provider::embedding::{EmbeddingAdapter, 嵌入用途};
use vp_knowledge_runtime::parser::{parse_bytes, DocumentFormat, ParseError};
use vp_knowledge_runtime::{
    ImportOutcome, ImportRequest, KnowledgeError as RuntimeError, KnowledgeRuntime,
};

/// 知识编排错误。
#[derive(Debug, thiserror::Error)]
pub enum KnowledgeError {
    #[error("知识运行时错误：{0}")]
    Runtime(#[from] RuntimeError),

    #[error("仓储错误：{0}")]
    Repository(#[from] RepositoryError),

    #[error("找不到知识条目：{0}")]
    NotFound(String),

    #[error("知识条目不合法：{0}")]
    InvalidItem(#[from] KnowledgeItemError),

    #[error("文档解析失败：{0}")]
    Parse(#[from] ParseError),

    #[error("识别不出文件格式：{0}")]
    UnsupportedFile(String),

    #[error("嵌入模型调用失败：{0}")]
    Embedding(#[from] vp_provider::adapter::ProviderError),
}

/// 文档导入请求。
#[derive(Debug, Clone)]
pub struct DocumentImportRequest {
    /// 归属的数字人。
    pub person_id: String,
    /// 原始文件名（含扩展名），用来判断格式与兜底标题。
    pub file_name: String,
    /// 文件内容。
    pub bytes: Vec<u8>,
    /// 来源位置。
    pub source_uri: String,
    /// 分类。
    pub knowledge_type: String,
    /// 显式标题；不给就自动识别。
    pub title: Option<String>,
    /// 敏感级别。
    pub sensitivity: Sensitivity,
    /// 生效时间。
    pub valid_from: Option<DateTime<Utc>>,
    /// 失效时间。
    pub valid_until: Option<DateTime<Utc>>,
    /// 显式要求人工裁决。
    pub needs_human: Option<bool>,
}

/// 文档导入结果。
#[derive(Debug, Clone)]
pub struct DocumentImportOutcome {
    /// 导入结果：条目、切片与核验结论。
    pub outcome: ImportOutcome,
    /// 识别出的文档格式。
    pub format: DocumentFormat,
    /// 自动识别出的标题；没识别出来时为空。
    pub detected_title: Option<String>,
}

/// 知识编排服务。
pub struct KnowledgeService<'a> {
    knowledge: &'a dyn KnowledgeRepository,
    search: &'a dyn KnowledgeSearchRepository,
    /// 向量仓储。没挂上就只走关键词检索。
    embeddings: Option<&'a dyn EmbeddingRepository>,
    /// 嵌入模型。没挂上就没有向量。
    embedding: Option<&'a dyn EmbeddingAdapter>,
}

impl<'a> KnowledgeService<'a> {
    pub fn new(
        knowledge: &'a dyn KnowledgeRepository,
        search: &'a dyn KnowledgeSearchRepository,
    ) -> Self {
        Self {
            knowledge,
            search,
            embeddings: None,
            embedding: None,
        }
    }

    /// 挂上向量仓储与嵌入模型。
    ///
    /// 检索从此变成两条路：关键词（BM25）与向量（余弦相似度），
    /// 两路结果按名次融合。挂不上就退回只有关键词的老路。
    pub fn with_embeddings(
        mut self,
        embeddings: &'a dyn EmbeddingRepository,
        embedding: &'a dyn EmbeddingAdapter,
    ) -> Self {
        self.embeddings = Some(embeddings);
        self.embedding = Some(embedding);
        self
    }

    /// 知识运行时。
    fn runtime(&self) -> KnowledgeRuntime<'_> {
        KnowledgeRuntime::new(self.knowledge, self.search)
    }

    /// 导入一份资料：清洗、切块、核验、入库并建索引。
    pub fn import(&self, request: ImportRequest) -> Result<ImportOutcome, KnowledgeError> {
        Ok(self.runtime().import(request)?)
    }

    /// 导入一份**文件**：先解析出正文，再走导入流水线。
    ///
    /// 标题优先取调用方给的；没给就用文档里识别到的标题；
    /// 都识别不到就用文件名（去掉扩展名）。
    pub fn import_document(
        &self,
        request: DocumentImportRequest,
    ) -> Result<DocumentImportOutcome, KnowledgeError> {
        let format = DocumentFormat::from_file_name(&request.file_name)
            .ok_or_else(|| KnowledgeError::UnsupportedFile(request.file_name.clone()))?;
        let 解析 = parse_bytes(&request.bytes, format)?;

        let 标题 = request
            .title
            .clone()
            .or_else(|| 解析.title.clone())
            .unwrap_or_else(|| 文件名标题(&request.file_name));

        let outcome = self.runtime().import(ImportRequest {
            person_id: request.person_id,
            knowledge_id: None,
            title: 标题,
            knowledge_type: request.knowledge_type,
            content: 解析.text,
            source_uri: request.source_uri,
            source_locator: None,
            sensitivity: request.sensitivity,
            valid_from: request.valid_from,
            valid_until: request.valid_until,
            needs_human: request.needs_human,
        })?;

        Ok(DocumentImportOutcome {
            outcome,
            format,
            detected_title: 解析.title,
        })
    }

    /// 列出知识条目。
    pub fn list(
        &self,
        person_id: &str,
        filter: &KnowledgeFilter,
    ) -> Result<Vec<KnowledgeItem>, KnowledgeError> {
        Ok(self.knowledge.list_items(person_id, filter)?)
    }

    /// 检索知识，默认只取生效且核验通过的条目。
    ///
    /// 两条路：关键词命中（BM25）与向量命中（余弦相似度）。
    /// 两路的名次用 RRF 融合——BM25 分与余弦相似度不是一个量纲，
    /// 直接相加没有意义，只看名次不看分。
    pub fn retrieve(
        &self,
        person_id: &str,
        text: &str,
        limit: usize,
    ) -> Result<Vec<SearchHit>, KnowledgeError> {
        let 关键词 = self.runtime().retrieve(person_id, text, limit)?;

        let (Some(仓储), Some(模型)) = (self.embeddings, self.embedding) else {
            return Ok(关键词);
        };

        // 嵌入模型挂了不该让检索整个失败：退回关键词那条路。
        let 查询向量 = match 模型.embed(&[text.to_string()], 嵌入用途::查询) {
            Ok(向量) => 向量.into_iter().next().unwrap_or_default(),
            Err(_) => return Ok(关键词),
        };
        if 查询向量.is_empty() {
            return Ok(关键词);
        }

        let 向量命中 = 仓储.search_by_vector(person_id, &查询向量, limit)?;
        Ok(融合(关键词, 向量命中, limit))
    }

    /// 给一个条目的切片算向量并存起来。
    ///
    /// 返回算了几条。没有嵌入模型时返回 0——不报错：
    /// 向量是检索的加分项，不是知识本身。
    pub fn 索引向量(&self, person_id: &str, knowledge_id: &str) -> Result<usize, KnowledgeError> {
        let (Some(仓储), Some(模型)) = (self.embeddings, self.embedding) else {
            return Ok(0);
        };

        let 切片 = self.knowledge.list_chunks(knowledge_id)?;
        if 切片.is_empty() {
            return Ok(0);
        }

        let 文本: Vec<String> = 切片.iter().map(|切片| 切片.content.clone()).collect();
        let 向量 = 模型.embed(&文本, 嵌入用途::入库)?;

        let mut 数量 = 0;
        for (切片, 向量) in 切片.iter().zip(向量) {
            仓储.save_embedding(&EmbeddingRecord::new(
                切片.chunk_id.clone(),
                切片.knowledge_id.clone(),
                person_id,
                模型.provider_id(),
                模型.model_id(),
                向量,
            ))?;
            数量 += 1;
        }
        Ok(数量)
    }

    /// 重建某个数字人的全部向量。
    pub fn 重建向量(&self, person_id: &str) -> Result<usize, KnowledgeError> {
        let 条目列表 = self.knowledge.list_items(person_id, &KnowledgeFilter::new())?;
        let mut 数量 = 0;
        for 条目 in 条目列表 {
            数量 += self.索引向量(person_id, &条目.knowledge_id)?;
        }
        Ok(数量)
    }

    /// 删除知识条目，并重建索引。
    pub fn remove(&self, knowledge_id: &str) -> Result<(), KnowledgeError> {
        let item = self
            .knowledge
            .load_item(knowledge_id)?
            .ok_or_else(|| KnowledgeError::NotFound(knowledge_id.to_string()))?;
        self.knowledge.delete_item(knowledge_id)?;
        self.runtime().reindex(&item.person_id)?;
        Ok(())
    }

    /// 人工裁决待复核条目（L3）。
    ///
    /// 通过则条目生效，不通过则驳回；裁决结果写进核验人与核验时间。
    pub fn human_review(
        &self,
        knowledge_id: &str,
        approved: bool,
        editor_id: &str,
    ) -> Result<KnowledgeItem, KnowledgeError> {
        let mut item = self
            .knowledge
            .load_item(knowledge_id)?
            .ok_or_else(|| KnowledgeError::NotFound(knowledge_id.to_string()))?;
        item.record_human_review(approved, Some(editor_id))?;
        self.knowledge.save_item(&item)?;
        Ok(item)
    }

    /// 重建某个数字人的全文索引。
    pub fn reindex(&self, person_id: &str) -> Result<(), KnowledgeError> {
        self.runtime().reindex(person_id)?;
        Ok(())
    }
}

/// 用文件名当标题：去掉扩展名与目录。
fn 文件名标题(文件名: &str) -> String {
    let 名字 = 文件名
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(文件名)
        .trim();
    let 去扩展名 = match 名字.rfind('.') {
        Some(位置) if 位置 > 0 => &名字[..位置],
        _ => 名字,
    };
    if 去扩展名.is_empty() {
        名字.to_string()
    } else {
        去扩展名.to_string()
    }
}

/// 融合两路命中。
///
/// **倒数排名融合（RRF）**：只看名次不看分数。
/// 关键词的 BM25 分与向量的余弦相似度不是一个量纲（一个无上界、
/// 一个在 -1 到 1 之间），直接相加没有意义；名次却可以比。
/// 常数 60 是文献里的常用值：名次靠后的加分被压得足够扁，
/// 但不为零——两路都排前面的片段要能赢过只有一路排前面的。
fn 融合(关键词: Vec<SearchHit>, 向量: Vec<SearchHit>, limit: usize) -> Vec<SearchHit> {
    const 常数: f64 = 60.0;

    // 只有一路有结果时，不融合：直接按原来的分返回。
    if 关键词.is_empty() || 向量.is_empty() {
        let mut 结果 = if 关键词.is_empty() { 向量 } else { 关键词 };
        结果.truncate(limit);
        return 结果;
    }

    let mut 分数: BTreeMap<String, (f64, SearchHit)> = BTreeMap::new();
    for (名次, 命中) in 关键词.iter().enumerate() {
        let 项 = 分数
            .entry(命中.chunk_id.clone())
            .or_insert_with(|| (0.0, 命中.clone()));
        项.0 += 1.0 / (常数 + 名次 as f64 + 1.0);
    }
    for (名次, 命中) in 向量.iter().enumerate() {
        let 项 = 分数
            .entry(命中.chunk_id.clone())
            .or_insert_with(|| (0.0, 命中.clone()));
        项.0 += 1.0 / (常数 + 名次 as f64 + 1.0);
    }

    let mut 结果: Vec<SearchHit> = 分数
        .into_values()
        .map(|(分, mut 命中)| {
            // score 记的是融合后的排名分：BM25 分与余弦相似度不能混着给。
            命中.score = 分;
            命中
        })
        .collect();
    结果.sort_by(|左, 右| 右.score.partial_cmp(&左.score).unwrap_or(std::cmp::Ordering::Equal));
    结果.truncate(limit);
    结果
}
