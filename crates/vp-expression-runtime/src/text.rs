//! 文本模态适配器与产物落盘。
//!
//! P3 只交付文本模态（`kernel.md` §13.4）；图片、音视频在 P5 由各自的
//! 适配器补齐。这里的实现把一条完整链路走通：
//! 执行上下文 → 供应方生成 → 落盘 → 记产物与溯源 → 身份一致性检查。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use chrono::Utc;
use sha2::{Digest, Sha256};
use vp_domain::artifact::{Artifact, KnowledgeClaimRef, Modality, Provenance};
use vp_domain::ports::{ArtifactRepository, RepositoryError};
use vp_provider::{GenerationRequest, ModelAdapter, ProviderError};

/// 表达运行时错误。
#[derive(Debug, thiserror::Error)]
pub enum ExpressionError {
    #[error("供应方调用失败：{0}")]
    Provider(#[from] ProviderError),

    #[error("仓储操作失败：{0}")]
    Repository(#[from] RepositoryError),

    #[error("产物落盘失败：{0}")]
    Io(String),

    #[error("身份一致性检查不通过：{0}")]
    Identity(String),
}

/// 一次表达请求。
///
/// 这里的字段就是被冻结的执行上下文（`kernel.md` §2.3.3）：
/// 人格版本、知识快照、技能版本、提示模板版本、模型标识都要带上，
/// 它们会原样进溯源。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpressionRequest {
    /// 产物属于谁。
    pub person_id: String,
    /// 期望使用的模型供应方。
    ///
    /// 必须与运行时绑定的供应方一致：冻结执行上下文时供应方是要记下来的
    /// 一环（`kernel.md` §2.3.3），对不上说明调用方与运行时不是一套配置。
    pub provider_id: String,
    /// 产出这个产物的任务。
    pub task_id: Option<String>,
    /// 产物标识。
    pub artifact_id: String,
    /// 产物标题。
    pub title: Option<String>,
    /// 生成时固定的人格版本。
    pub persona_release_id: Option<String>,
    /// 生成时固定的知识快照。
    pub knowledge_snapshot_id: Option<String>,
    /// 实际使用的记忆选择（JSON 文本）。
    pub memory_selection: Option<String>,
    /// 实际使用的技能版本。
    pub skill_version_id: Option<String>,
    /// 提示模板版本。
    pub prompt_template_version: Option<String>,
    /// 模型标识。
    pub model_id: String,
    /// 系统提示：人格与模板已经由调用方拼好。
    pub system_prompt: String,
    /// 用户输入。
    pub user_prompt: String,
    /// 附加上下文：检索到的知识片段、历史消息。
    pub context: Vec<String>,
    /// 模型参数。
    pub parameters: BTreeMap<String, String>,
    /// 产物引用的知识条目。
    pub claim_refs: Vec<KnowledgeClaimRef>,
}

impl ExpressionRequest {
    /// 校验请求是否可以执行。
    pub fn validate(&self) -> Result<(), ExpressionError> {
        if self.person_id.trim().is_empty() {
            return Err(ExpressionError::Identity("产物缺少归属的数字人".into()));
        }
        if self.artifact_id.trim().is_empty() {
            return Err(ExpressionError::Identity("产物缺少标识".into()));
        }
        if self.model_id.trim().is_empty() {
            return Err(ExpressionError::Identity("缺少模型标识".into()));
        }
        Ok(())
    }
}

/// 一次表达的结局。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpressionOutcome {
    /// 生成的内容。
    pub content: String,
    /// 落盘后的产物。
    pub artifact: Artifact,
    /// 产物的溯源。
    pub provenance: Provenance,
}

/// 模态适配器：把表达请求投影成某个模态的调用。
///
/// P3 只有文本一个模态；P5 引入图片、音视频时在这里加实现，
/// 表达运行时的主流程不用改。
pub trait ModalityAdapter {
    /// 这个适配器处理的模态。
    fn modality(&self) -> Modality;

    /// 模态对应的文件扩展名。
    fn extension(&self) -> &'static str;

    /// 模态对应的 MIME 类型。
    fn mime_type(&self) -> &'static str;
}

/// 文本模态适配器。
#[derive(Debug, Clone, Copy)]
pub struct TextAdapter;

impl ModalityAdapter for TextAdapter {
    fn modality(&self) -> Modality {
        Modality::Text
    }

    fn extension(&self) -> &'static str {
        "md"
    }

    fn mime_type(&self) -> &'static str {
        "text/markdown"
    }
}

/// 表达运行时。
///
/// 只依赖供应方接口与产物仓储接口：换成任何实现都应当能工作。
pub struct ExpressionRuntime<'a> {
    provider: &'a dyn ModelAdapter,
    artifacts: &'a dyn ArtifactRepository,
    assets_dir: PathBuf,
    adapter: Box<dyn ModalityAdapter>,
}

impl<'a> ExpressionRuntime<'a> {
    /// 绑定供应方、产物仓储与资产目录。
    pub fn new(
        provider: &'a dyn ModelAdapter,
        artifacts: &'a dyn ArtifactRepository,
        assets_dir: impl Into<PathBuf>,
    ) -> Self {
        Self {
            provider,
            artifacts,
            assets_dir: assets_dir.into(),
            adapter: Box::new(TextAdapter),
        }
    }

    /// 换成别的模态适配器。
    pub fn with_adapter(mut self, adapter: Box<dyn ModalityAdapter>) -> Self {
        self.adapter = adapter;
        self
    }

    /// 资产目录。
    pub fn assets_dir(&self) -> &Path {
        &self.assets_dir
    }

    /// 表达一次：生成 → 落盘 → 记产物与溯源。
    pub fn express(
        &self,
        request: ExpressionRequest,
    ) -> Result<ExpressionOutcome, ExpressionError> {
        request.validate()?;

        let 生成请求 = GenerationRequest {
            provider_id: self.provider.provider_id().to_string(),
            model_id: request.model_id.clone(),
            system_prompt: request.system_prompt.clone(),
            user_prompt: request.user_prompt.clone(),
            context: request.context.clone(),
            modality: self.adapter.modality(),
            parameters: request.parameters.clone(),
        };

        let 响应 = self.provider.generate(&生成请求)?;

        let 路径 = self.落盘(&request, &响应.content)?;
        let 摘要 = 摘要hex(响应.content.as_bytes());
        let 大小 = 响应.content.len() as i64;

        let mut artifact = Artifact::new(
            request.person_id.clone(),
            request.artifact_id.clone(),
            self.adapter.modality(),
            路径.to_string_lossy().to_string(),
        )
        .map_err(|e| ExpressionError::Identity(e.to_string()))?;
        artifact.title = request.title.clone();
        artifact.task_id = request.task_id.clone();
        artifact.record_digest(&摘要, 大小);
        artifact.mime_type = Some(self.adapter.mime_type().to_string());

        let provenance = Provenance {
            artifact_id: request.artifact_id.clone(),
            persona_release_id: request.persona_release_id.clone(),
            knowledge_snapshot_id: request.knowledge_snapshot_id.clone(),
            memory_selection: request.memory_selection.clone(),
            skill_version_id: request.skill_version_id.clone(),
            prompt_template_version: request.prompt_template_version.clone(),
            provider_id: Some(self.provider.provider_id().to_string()),
            model_id: Some(request.model_id.clone()),
            model_version: 响应.model_version.clone(),
            model_parameters: 参数转json(&request.parameters)?,
            claim_refs: request.claim_refs.clone(),
            evaluation_id: None,
            created_at: Utc::now(),
        };

        self.检查身份(&request, &provenance)?;

        self.artifacts.save_artifact(&artifact)?;
        self.artifacts.save_provenance(&provenance)?;

        Ok(ExpressionOutcome {
            content: 响应.content,
            artifact,
            provenance,
        })
    }

    /// 把内容写进资产目录。
    fn 落盘(&self, request: &ExpressionRequest, content: &str) -> Result<PathBuf, ExpressionError> {
        std::fs::create_dir_all(&self.assets_dir)
            .map_err(|e| ExpressionError::Io(format!("创建资产目录失败：{e}")))?;

        let 文件名 = format!("{}.{}", request.artifact_id, self.adapter.extension());
        let 路径 = self.assets_dir.join(文件名);
        std::fs::write(&路径, content.as_bytes())
            .map_err(|e| ExpressionError::Io(format!("写入产物失败：{e}")))?;
        Ok(路径)
    }

    /// 产物生成后的身份一致性检查。
    ///
    /// 两件事必须成立：
    ///
    /// 1. 请求要的供应方就是运行时绑着的那个——冻结执行上下文时供应方是
    ///    要记下来的一环，对不上说明调用方与运行时不是一套配置。
    /// 2. 溯源必须自洽：人格版本、模型供应方、模型标识、提示模板版本
    ///    都要固定在溯源里。缺任何一项，说明这次执行没有冻结住上下文，
    ///    产物不该被记下来（`kernel.md` §2.3.3）。
    fn 检查身份(
        &self,
        request: &ExpressionRequest,
        provenance: &Provenance,
    ) -> Result<(), ExpressionError> {
        if request.provider_id.trim() != self.provider.provider_id() {
            return Err(ExpressionError::Identity(format!(
                "请求要的是供应方 {}，运行时绑的是 {}",
                request.provider_id,
                self.provider.provider_id()
            )));
        }
        provenance
            .validate()
            .map_err(|e| ExpressionError::Identity(e.to_string()))?;
        Ok(())
    }
}

/// 模型参数转 JSON 文本。
fn 参数转json(parameters: &BTreeMap<String, String>) -> Result<Option<String>, ExpressionError> {
    if parameters.is_empty() {
        return Ok(None);
    }
    let 文本 = serde_json::to_string(parameters)
        .map_err(|e| ExpressionError::Identity(format!("模型参数序列化失败：{e}")))?;
    Ok(Some(文本))
}

/// 内容摘要：sha256 十六进制。
fn 摘要hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
