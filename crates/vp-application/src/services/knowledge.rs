//! 知识编排服务。
//!
//! 应用层通过仓储接口协调知识的导入、检索与治理，
//! 并**不直接依赖具体存储实现**（`docs/kernel.md` §8.1 约束 3）。
//!
//! **语义核验（L2）的开关在这一层读**（`docs/kernel.md` §2.7.4）：
//! 开关写在设置里，判别器由组合根注入，
//! 「这次要不要跑、能不能跑」由这里裁决。

use chrono::{DateTime, Utc};
use vp_domain::knowledge::{
    判别器情况, 语义判别器, 语义核验安排, EmbeddingRecord, KnowledgeFilter, KnowledgeItem,
    KnowledgeItemError, SearchHit, SearchQuery, Sensitivity,
};
use vp_domain::ports::{
    EmbeddingRepository, KnowledgeRepository, KnowledgeSearchRepository, RepositoryError,
    SettingsRepository,
};
use vp_domain::settings::{
    CAPABILITY_KNOWLEDGE_VERIFICATION, CAPABILITY_PRIVACY, SWITCH_ALLOW_KNOWLEDGE_CHUNKS,
    SWITCH_ALLOW_REMOTE_CALLS, SWITCH_L2_SEMANTIC,
};
use vp_provider::embedding::{EmbeddingAdapter, 嵌入用途};
use vp_provider::rerank::RerankAdapter;
use vp_knowledge_runtime::parser::{parse_bytes, DocumentFormat, ParseError};
use vp_knowledge_runtime::{
    ImportOutcome, ImportRequest, KnowledgeError as RuntimeError, KnowledgeRuntime,
};

use crate::services::settings::{SettingsService, SettingsServiceError};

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

    #[error("能力配置读取失败：{0}")]
    Settings(#[from] SettingsServiceError),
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
    /// 本次导入要不要做语义核验（L2）。
    ///
    /// **`None` 是「跟随全局默认」**：全局开关关着就这次也不做。
    /// 界面上的勾选框默认跟着全局走，用户改了才是这一批的显式选择
    /// （`docs/ui.md` §4.8）。
    pub 启用语义核验: Option<bool>,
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
    /// 重排器。没挂上就没有精排，顺序还是融合后的名次。
    rerank: Option<&'a dyn RerankAdapter>,
    /// 语义判别器。没挂上就没有 L2——L2 默认关闭（`docs/kernel.md` §2.7.4）。
    judge: Option<&'a dyn 语义判别器>,
    /// 能力配置仓储：读 L2 开关与隐私开关。
    ///
    /// **没挂上就当开关都关着**：读不到配置不等于用户同意了。
    settings: Option<&'a dyn SettingsRepository>,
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
            rerank: None,
            judge: None,
            settings: None,
        }
    }

    /// 挂上语义判别器：L2 由此才有得跑。
    ///
    /// **挂上不等于启用**：还要看开关（`with_settings` 挂上的那份配置）
    /// 与用户这次的勾选。没挂上判别器时 L2 记「跳过」并写明原因，
    /// 不假装跑过。
    pub fn with_semantic_judge(mut self, judge: &'a dyn 语义判别器) -> Self {
        self.judge = Some(judge);
        self
    }

    /// 挂上能力配置仓储：读 L2 开关与隐私开关。
    pub fn with_settings(mut self, settings: &'a dyn SettingsRepository) -> Self {
        self.settings = Some(settings);
        self
    }

    /// 挂上重排器。
    ///
    /// 检索从「两路融合」变成「两路融合 + 一次精排」。挂不上就还是
    /// 融合后的顺序——重排是可选的，不该变成检索的必要条件。
    pub fn with_rerank(mut self, rerank: &'a dyn RerankAdapter) -> Self {
        self.rerank = Some(rerank);
        self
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
    ///
    /// `启用语义核验` 是这一批要不要做 L2：`None` 跟随全局默认。
    pub fn import(
        &self,
        request: ImportRequest,
        启用语义核验: Option<bool>,
    ) -> Result<ImportOutcome, KnowledgeError> {
        let 安排 = self.语义安排(启用语义核验)?;
        Ok(self.runtime().import_with_semantic(request, 安排)?)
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

        let 安排 = self.语义安排(request.启用语义核验)?;
        let outcome = self.runtime().import_with_semantic(
            ImportRequest {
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
            },
            安排,
        )?;

        Ok(DocumentImportOutcome {
            outcome,
            format,
            detected_title: 解析.title,
        })
    }

    /// 这次导入的语义核验安排。
    ///
    /// **顺序有讲究**：先看这次要不要，再看能不能。
    /// 用户没勾、或者全局开关关着，就不去读隐私开关——
    /// 少读一点是一点。
    ///
    /// **不能跑的时候也要说清为什么**：跳过与「未启用」不是一回事，
    /// 界面上要让人知道是「不许发」还是「没开」（`AGENTS.md` §9.1）。
    fn 语义安排(&self, 本次: Option<bool>) -> Result<语义核验安排<'a>, KnowledgeError> {
        let 启用 = match 本次 {
            Some(值) => 值,
            None => self.开关(CAPABILITY_KNOWLEDGE_VERIFICATION, SWITCH_L2_SEMANTIC)?,
        };
        if !启用 {
            return Ok(语义核验安排::未启用);
        }

        let Some(判别器) = self.judge else {
            return Ok(语义核验安排::跳过(
                "本实例没有挂上语义判别器，语义核验没有跑".to_string(),
            ));
        };

        match 判别器.情况() {
            判别器情况::占位 => Ok(语义核验安排::跳过(
                "本机没有配置真实模型（当前是占位模型），语义核验没有跑".to_string(),
            )),
            判别器情况::远程 => {
                if self.允许发往远程()? {
                    Ok(语义核验安排::判定(判别器))
                } else {
                    Ok(语义核验安排::跳过(
                        "用户禁止把知识内容发往远程，语义核验已跳过".to_string(),
                    ))
                }
            }
            判别器情况::本地 => Ok(语义核验安排::判定(判别器)),
        }
    }

    /// 允不允许把知识内容发往远程。
    ///
    /// **两个开关都要开**：一个是「允许远程调用」，一个是「允许发送知识片段」。
    /// 少开一个都不发——L2 发的就是知识正文（`docs/kernel.md` §11.2）。
    fn 允许发往远程(&self) -> Result<bool, KnowledgeError> {
        Ok(self.开关(CAPABILITY_PRIVACY, SWITCH_ALLOW_REMOTE_CALLS)?
            && self.开关(CAPABILITY_PRIVACY, SWITCH_ALLOW_KNOWLEDGE_CHUNKS)?)
    }

    /// 读一个能力开关。
    ///
    /// **读不到就当关着**：读不到配置不等于用户同意了。
    fn 开关(&self, 能力: &str, 键: &str) -> Result<bool, KnowledgeError> {
        let Some(仓储) = self.settings else {
            return Ok(false);
        };
        let 配置 = SettingsService::new(仓储).能力配置(能力, None)?;
        Ok(配置.开关(键))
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
        let 查询 = SearchQuery::for_retrieval(person_id, text).with_limit(limit);
        Ok(crate::services::retrieval::混合检索(
            self.search,
            self.embeddings,
            self.embedding,
            self.rerank,
            &查询,
        )?)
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

