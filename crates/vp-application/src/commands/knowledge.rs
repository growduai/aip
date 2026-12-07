//! 知识命令：导入、检索、裁决与索引重建。
//!
//! 知识相关的 JSON 字段沿用领域模型的 snake_case，
//! 与 `vp_domain::knowledge` 的序列化结果逐字对应。
//!
//! 依赖走仓储接口——具体实现由桌面壳这个组合根注入
//! （`docs/kernel.md` §8.1 约束 3）。向量那路与重排器都是可选的：
//! 没挂上就退回只有关键词的老路，检索照样能用。

use std::path::{Path, PathBuf};

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use vp_domain::knowledge::{KnowledgeItem, SearchHit, Sensitivity, VerificationOutcome, 语义判别器};
use vp_domain::ports::{
    EmbeddingRepository, KnowledgeRepository, KnowledgeSearchRepository, SettingsRepository,
};
use vp_knowledge_runtime::parser::DocumentFormat;
use vp_knowledge_runtime::ImportRequest;
use vp_provider::embedding::EmbeddingAdapter;
use vp_provider::rerank::RerankAdapter;

use crate::events::{事件名, 事件发布器, 标识事件};
use crate::services::knowledge::{DocumentImportRequest, KnowledgeError, KnowledgeService};

/// 默认裁决人：本地用户在界面上做的裁决。
const 默认裁决人: &str = "user";

/// 知识命令的错误。
///
/// 编排层的错误原样透出——它已经把「缺什么、怎么办」说清楚了；
/// 文件读写与输入问题另立两类，别混成一句「出错了」。
#[derive(Debug, thiserror::Error)]
pub enum 知识命令错误 {
    /// 知识编排层不通过。
    #[error("{0}")]
    编排(#[from] KnowledgeError),

    /// 文件读写失败。
    #[error("{0}")]
    文件(String),

    /// 输入不合法。
    #[error("{0}")]
    输入(String),
}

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
    /// 本次导入要不要做语义核验（L2）。
    ///
    /// **`None` 是「跟随全局默认」**：全局开关关着就这次也不做
    /// （`docs/ui.md` §4.8 的单独勾选项与全局开关解耦）。
    #[serde(default)]
    pub enable_semantic_verification: Option<bool>,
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
    /// 本次导入要不要做语义核验（L2）。`None` 是「跟随全局默认」。
    #[serde(default)]
    pub enable_semantic_verification: Option<bool>,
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

/// 知识命令。
///
/// 检索要走两路：关键词（BM25）与向量（余弦相似度）。
/// 向量那路要嵌入模型与向量仓储，重排要重排器——都挂不上就退回老路，
/// 但不能因此说「检索不可用」。
pub struct 知识命令<'a> {
    knowledge: &'a dyn KnowledgeRepository,
    search: &'a dyn KnowledgeSearchRepository,
    /// 向量仓储。没挂上就只走关键词检索。
    embeddings: Option<&'a dyn EmbeddingRepository>,
    /// 嵌入模型。没挂上就没有向量。
    embedding: Option<&'a dyn EmbeddingAdapter>,
    /// 重排器。没挂上就没有精排，顺序还是融合后的名次。
    rerank: Option<&'a dyn RerankAdapter>,
    person_id: String,
    /// 知识资产目录：导入的原始文件落在这儿。
    资产目录: PathBuf,
    /// 事件发布口：导入与重建索引都是长活，界面上得看得见它走到哪儿了。
    events: Option<&'a dyn 事件发布器>,
    /// 语义判别器。没挂上就没有 L2（`docs/kernel.md` §2.7.4）。
    judge: Option<&'a dyn 语义判别器>,
    /// 能力配置仓储：读 L2 开关与隐私开关。
    settings: Option<&'a dyn SettingsRepository>,
}

impl<'a> 知识命令<'a> {
    /// 造一个知识命令。
    pub fn new(
        knowledge: &'a dyn KnowledgeRepository,
        search: &'a dyn KnowledgeSearchRepository,
        person_id: &str,
        资产目录: PathBuf,
    ) -> Self {
        Self {
            knowledge,
            search,
            embeddings: None,
            embedding: None,
            rerank: None,
            person_id: person_id.to_string(),
            资产目录,
            events: None,
            judge: None,
            settings: None,
        }
    }

    /// 挂上语义判别器：L2 由此才有得跑。
    ///
    /// **挂上不等于启用**：还要看开关与用户这次的勾选。
    pub fn with_semantic_judge(mut self, judge: &'a dyn 语义判别器) -> Self {
        self.judge = Some(judge);
        self
    }

    /// 挂上能力配置仓储：读 L2 开关与隐私开关。
    pub fn with_settings(mut self, settings: &'a dyn SettingsRepository) -> Self {
        self.settings = Some(settings);
        self
    }

    /// 挂上事件发布口。
    pub fn 挂上事件(mut self, events: &'a dyn 事件发布器) -> Self {
        self.events = Some(events);
        self
    }

    /// 发一条只带标识的事件。
    ///
    /// 发不出去不算失败：导入结果已经落库了，
    /// 事件只是让界面快一步知道（`docs/kernel.md` §2.6.3）。
    fn 发(&self, 名字: &'static str, id: &str) {
        if let Some(events) = self.events {
            events.发布(&标识事件(名字, id, &self.person_id));
        }
    }

    /// 挂上向量仓储与嵌入模型。
    pub fn with_embeddings(
        mut self,
        embeddings: &'a dyn EmbeddingRepository,
        embedding: &'a dyn EmbeddingAdapter,
    ) -> Self {
        self.embeddings = Some(embeddings);
        self.embedding = Some(embedding);
        self
    }

    /// 挂上重排器。
    pub fn with_rerank(mut self, rerank: &'a dyn RerankAdapter) -> Self {
        self.rerank = Some(rerank);
        self
    }

    /// 知识编排服务。
    fn service(&self) -> KnowledgeService<'a> {
        let mut 服务 = KnowledgeService::new(self.knowledge, self.search);
        if let (Some(仓储), Some(模型)) = (self.embeddings, self.embedding) {
            服务 = 服务.with_embeddings(仓储, 模型);
        }
        if let Some(重排) = self.rerank {
            服务 = 服务.with_rerank(重排);
        }
        if let Some(判别器) = self.judge {
            服务 = 服务.with_semantic_judge(判别器);
        }
        if let Some(配置) = self.settings {
            服务 = 服务.with_settings(配置);
        }
        服务
    }

    /// 列出当前数字人的全部知识条目。
    pub fn 列出知识(&self) -> Result<Vec<KnowledgeItem>, 知识命令错误> {
        Ok(self
            .service()
            .list(&self.person_id, &Default::default())?)
    }

    /// 导入一份资料。
    pub fn 导入知识(
        &self,
        request: ImportKnowledgeRequest,
    ) -> Result<ImportKnowledgeOutcome, 知识命令错误> {
        let service = self.service();
        let person_id = self.person_id.clone();

        let outcome = service.import(ImportRequest {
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
        }, request.enable_semantic_verification)?;

        // 顺带把向量建上：建不上不算导入失败，但要把原因说清楚。
        let vector_warning = service
            .索引向量(&person_id, &outcome.item.knowledge_id)
            .err()
            .map(|错误| format!("向量索引没建成，检索少了一条向量那路：{错误}"));

        self.发(事件名::知识导入有进展, &outcome.item.knowledge_id);
        self.发(事件名::知识索引已完成, &outcome.item.knowledge_id);

        Ok(ImportKnowledgeOutcome {
            chunk_count: outcome.chunks.len(),
            item: outcome.item,
            verification: outcome.verification,
            vector_warning,
        })
    }

    /// 从文件导入一份资料。
    ///
    /// 原始文件先落进实例的知识资产目录，再交给解析层抽正文，
    /// 最后走导入流水线——知识条目的来源指向落盘后的资产文件。
    pub fn 导入知识文件(
        &self,
        request: ImportKnowledgeFileRequest,
    ) -> Result<ImportKnowledgeFileOutcome, 知识命令错误> {
        // 先认格式再解 base64：格式都不认识，解出来也没法解析，
        // 报错得说清是「格式不认识」而不是「内容坏了」。
        let format = DocumentFormat::from_file_name(&request.file_name).ok_or_else(|| {
            知识命令错误::编排(KnowledgeError::UnsupportedFile(request.file_name.clone()))
        })?;
        let bytes = BASE64
            .decode(request.content_base64.as_bytes())
            .map_err(|e| 知识命令错误::输入(format!("文件内容不是合法的 base64：{e}")))?;

        let 资产路径 = self.存入资产(&request.file_name, format, &bytes)?;
        let source_uri = request
            .source_uri
            .clone()
            .unwrap_or_else(|| format!("file://{}", 资产路径.display()));

        let service = self.service();
        let person_id = self.person_id.clone();

        let 结局 = service.import_document(DocumentImportRequest {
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
            启用语义核验: request.enable_semantic_verification,
        })?;

        // 顺带把向量建上：建不上不算导入失败，但要把原因说清楚。
        let vector_warning = service
            .索引向量(&person_id, &结局.outcome.item.knowledge_id)
            .err()
            .map(|错误| format!("向量索引没建成，检索少了一条向量那路：{错误}"));

        self.发(事件名::知识导入有进展, &结局.outcome.item.knowledge_id);
        self.发(事件名::知识索引已完成, &结局.outcome.item.knowledge_id);

        Ok(ImportKnowledgeFileOutcome {
            chunk_count: 结局.outcome.chunks.len(),
            item: 结局.outcome.item,
            verification: 结局.outcome.verification,
            format: 结局.format.as_str().to_string(),
            detected_title: 结局.detected_title,
            vector_warning,
        })
    }

    /// 检索知识。
    pub fn 检索知识(
        &self,
        text: &str,
        limit: Option<usize>,
    ) -> Result<Vec<SearchHit>, 知识命令错误> {
        Ok(self
            .service()
            .retrieve(&self.person_id, text, limit.unwrap_or(10))?)
    }

    /// 删除知识条目。
    pub fn 删除知识(&self, knowledge_id: &str) -> Result<(), 知识命令错误> {
        Ok(self.service().remove(knowledge_id)?)
    }

    /// 人工裁决待复核条目（L3）。
    pub fn 人工裁决(
        &self,
        knowledge_id: &str,
        approved: bool,
        editor_id: Option<&str>,
    ) -> Result<KnowledgeItem, 知识命令错误> {
        Ok(self
            .service()
            .human_review(knowledge_id, approved, editor_id.unwrap_or(默认裁决人))?)
    }

    /// 重建全文索引。
    pub fn 重建索引(&self) -> Result<(), 知识命令错误> {
        let service = self.service();
        let person_id = self.person_id.clone();
        service.reindex(&person_id)?;
        // 全文索引重建了，向量也得跟着重建：换了嵌入模型或维度就变了。
        service.重建向量(&person_id)?;
        self.发(事件名::知识索引已完成, &person_id);
        Ok(())
    }

    /// 把原始文件存进实例的知识资产目录。
    fn 存入资产(
        &self,
        file_name: &str,
        format: DocumentFormat,
        bytes: &[u8],
    ) -> Result<PathBuf, 知识命令错误> {
        std::fs::create_dir_all(&self.资产目录)
            .map_err(|e| 知识命令错误::文件(format!("创建知识资产目录失败：{e}")))?;

        let 名字 = format!(
            "{}-{}.{}",
            uuid::Uuid::new_v4(),
            安全文件名(file_name),
            format.extension()
        );
        let 路径 = self.资产目录.join(名字);
        std::fs::write(&路径, bytes)
            .map_err(|e| 知识命令错误::文件(format!("写入知识资产失败：{e}")))?;
        Ok(路径)
    }
}

/// 知识资产目录：导入的原始文件落在这儿。
///
/// 目录布局只在这里定一次——桌面壳与内部实现共用同一个落点。
pub fn 知识资产目录(root: &Path) -> PathBuf {
    root.join("data").join("assets").join("knowledge")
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
