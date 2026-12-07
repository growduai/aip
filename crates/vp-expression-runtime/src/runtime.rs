//! 表达运行时：模态适配、产物落盘、溯源记录。
//!
//! 依据 `docs/kernel.md` §4.5：表达运行时负责选择模态适配器、把执行上下文投影为
//! 具体模态的输入、调用 Provider 生成内容、产物落盘到本地资产目录、
//! 记录 Artifact 与 Provenance，并在产物生成后做身份一致性检查。
//!
//! **表达运行时不定义人格**，只消费调用方给的（已冻结的）执行上下文。
//! 它只依赖 `vp_domain::ports` 里的仓储接口，不依赖具体存储实现
//! （`docs/kernel.md` §8.1 约束 3）。
//!
//! P5 起多模态表达多了一层：**内容中间层**（Content IR）。
//! 所有模态吃的是同一份 IR，只是投出的说法不同——
//! 这样「文章、口播、视频说的是同一件事」才是结构上的保证，
//! 而不是靠人记得别写岔（`docs/kernel.md` §2.10）。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use sha2::{Digest, Sha256};
use vp_domain::artifact::{Artifact, KnowledgeClaimRef, Modality, Provenance};
use vp_domain::content_ir::ContentIr;
use vp_domain::expression_asset::IdentityAsset;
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

    #[error("这一模态需要内容中间层：{0}")]
    MissingIr(String),

    #[error("身份资产未获授权：{0}")]
    License(String),
}

/// 这次表达用的身份资产。
///
/// 声音与视觉身份资产是可版本化的载体（`docs/kernel.md` §13.6）：
/// 同一套数字人在不同模态里怎么说话、怎么好看，由它们决定。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AssetBundle {
    /// 声音资产：音色与语速。
    pub voice: Option<IdentityAsset>,
    /// 视觉资产：主色、配色与构图。
    pub visual: Option<IdentityAsset>,
}

/// 一份附加产物。
///
/// 模态不总是只产一个文件：视频要带一张封面帧，
/// 分镜清单是正片，封面帧是它的门面。
pub struct 附加产物 {
    /// 文件名。运行时把它和产物标识拼在一起落盘。
    pub 文件名: String,
    /// 文件内容。
    pub 内容: Vec<u8>,
}

/// 渲染上下文：适配器渲染产物时能用到的东西。
pub struct RenderContext<'a> {
    /// 这次用的身份资产。
    pub assets: &'a AssetBundle,
    /// 产物标识：附加文件的名字要跟它对得上。
    pub artifact_id: &'a str,
    /// 本次表达的使用范围。
    ///
    /// 授权检查按它判禁止范围：这次要往哪儿发、发给谁，
    /// 都在范围里写着。
    pub scopes: &'a [String],
    /// 出活时刻：授权有效期按它判。
    ///
    /// 时刻由调用方给，不在适配器里现取——否则「授权过期要拒绝」
    /// 这条规则没法被测试固定住。
    pub now: DateTime<Utc>,
}

/// 一次表达请求。
///
/// 这里的字段就是被冻结的执行上下文（`docs/kernel.md` §2.3.3）：
/// 人格版本、知识快照、技能版本、提示模板版本、模型标识都要带上，
/// 它们会原样进溯源。
#[derive(Debug, Clone, PartialEq)]
pub struct ExpressionRequest {
    /// 产物属于谁。
    pub person_id: String,
    /// 期望使用的模型供应方。
    ///
    /// 必须与运行时绑定的供应方一致：冻结执行上下文时供应方是要记下来的
    /// 一环（`docs/kernel.md` §2.3.3），对不上说明调用方与运行时不是一套配置。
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
    /// 附加上下文：检索到的知识片段、历史消息等。
    pub context: Vec<String>,
    /// 模型参数。
    pub parameters: BTreeMap<String, String>,
    /// 产物引用的知识条目。
    pub claim_refs: Vec<KnowledgeClaimRef>,
    /// 共享的内容中间层。
    ///
    /// 多模态表达必须带它：所有模态从同一份 IR 出发，
    /// 产物再通过 `content_ir_id` 指回它。单体模态的旧路径可以不带。
    pub ir: Option<ContentIr>,
    /// 这次用的身份资产。
    pub assets: AssetBundle,
    /// 本次表达的使用范围，授权检查按它判禁止范围。
    pub scopes: Vec<String>,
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
#[derive(Debug, Clone, PartialEq)]
pub struct ExpressionOutcome {
    /// 生成的稿件：这一模态的正文或脚本。
    pub content: String,
    /// 落盘后的产物。
    pub artifact: Artifact,
    /// 产物的溯源。
    pub provenance: Provenance,
}

/// 模态适配器：把共享的内容中间层投影成某个模态的产物。
///
/// P3 只有文本一个模态；P5 起文本、语音、图像、视频各有一个实现，
/// 表达运行时的主流程不用改。
pub trait ModalityAdapter {
    /// 这个适配器处理的模态。
    fn modality(&self) -> Modality;

    /// 模态对应的文件扩展名。
    fn extension(&self) -> &'static str;

    /// 模态对应的 MIME 类型。
    fn mime_type(&self) -> &'static str;

    /// 把共享的内容中间层投影成这一模态的稿件要求。
    ///
    /// 没有内容中间层时投影为空串：调用方自己已经带了要求，
    /// 旧路径（对话回复）不受影响。
    fn project(&self, ir: Option<&ContentIr>) -> String;

    /// 把这一模态的稿件渲染成产物字节。
    ///
    /// 文本模态渲染成正文，语音渲染成 WAV，图像渲染成 PNG，
    /// 视频渲染成分镜清单——产物一律是真文件，不是占位文本。
    fn render(
        &self,
        draft: &str,
        ir: Option<&ContentIr>,
        context: &RenderContext<'_>,
    ) -> Result<Vec<u8>, ExpressionError>;

    /// 这一模态额外产出的文件。
    ///
    /// 默认没有。视频用它带一张封面帧。
    fn 附加文件(
        &self,
        _draft: &str,
        _ir: Option<&ContentIr>,
        _context: &RenderContext<'_>,
    ) -> Result<Vec<附加产物>, ExpressionError> {
        Ok(Vec::new())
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
            adapter: Box::new(crate::adapters::TextAdapter),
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

    /// 内容中间层在资产目录里的路径。
    pub fn content_ir_path(&self, ir_id: &str) -> PathBuf {
        self.assets_dir
            .join("content-ir")
            .join(format!("{ir_id}.json"))
    }

    /// 把内容中间层落盘。
    ///
    /// 产物通过 `content_ir_id` 指回它：这样「这几个产物说的是同一件事」
    /// 这件事在库里查得到，在磁盘上也摸得着。
    pub fn save_content_ir(&self, ir: &ContentIr) -> Result<PathBuf, ExpressionError> {
        let 路径 = self.content_ir_path(&ir.ir_id);
        if let Some(目录) = 路径.parent() {
            std::fs::create_dir_all(目录)
                .map_err(|e| ExpressionError::Io(format!("创建内容中间层目录失败：{e}")))?;
        }
        let 文本 = serde_json::to_string_pretty(ir)
            .map_err(|e| ExpressionError::Identity(format!("内容中间层序列化失败：{e}")))?;
        std::fs::write(&路径, 文本.as_bytes())
            .map_err(|e| ExpressionError::Io(format!("写入内容中间层失败：{e}")))?;
        Ok(路径)
    }

    /// 表达一次：生成 → 渲染 → 落盘 → 记产物与溯源。
    pub fn express(
        &self,
        request: ExpressionRequest,
    ) -> Result<ExpressionOutcome, ExpressionError> {
        request.validate()?;

        let 投影 = self.adapter.project(request.ir.as_ref());
        let 用户提示 = if 投影.trim().is_empty() {
            request.user_prompt.clone()
        } else if request.user_prompt.trim().is_empty() {
            投影
        } else {
            format!("{投影}\n\n{}", request.user_prompt)
        };

        let 生成请求 = GenerationRequest {
            provider_id: self.provider.provider_id().to_string(),
            model_id: request.model_id.clone(),
            system_prompt: request.system_prompt.clone(),
            user_prompt: 用户提示,
            context: request.context.clone(),
            modality: self.adapter.modality(),
            parameters: request.parameters.clone(),
        };

        let 响应 = self.provider.generate(&生成请求)?;

        let 上下文 = RenderContext {
            assets: &request.assets,
            artifact_id: &request.artifact_id,
            scopes: &request.scopes,
            now: Utc::now(),
        };
        let 字节 = self
            .adapter
            .render(&响应.content, request.ir.as_ref(), &上下文)?;
        let 附加 = self
            .adapter
            .附加文件(&响应.content, request.ir.as_ref(), &上下文)?;

        let 路径 = self.落盘(&request, &字节)?;
        for 文件 in &附加 {
            self.落盘附加(&request, 文件)?;
        }
        let 摘要 = 摘要hex(&字节);
        let 大小 = 字节.len() as i64;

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
        artifact.content_ir_id = request.ir.as_ref().map(|ir| ir.ir_id.clone());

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
            identity_contract_version: None,
        engine_id: None,
        engine_version: None,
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
    fn 落盘(&self, request: &ExpressionRequest, bytes: &[u8]) -> Result<PathBuf, ExpressionError> {
        std::fs::create_dir_all(&self.assets_dir)
            .map_err(|e| ExpressionError::Io(format!("创建资产目录失败：{e}")))?;

        let 文件名 = format!("{}.{}", request.artifact_id, self.adapter.extension());
        let 路径 = self.assets_dir.join(文件名);
        std::fs::write(&路径, bytes)
            .map_err(|e| ExpressionError::Io(format!("写入产物失败：{e}")))?;
        Ok(路径)
    }

    /// 把附加产物写进资产目录，文件名跟产物标识对得上。
    fn 落盘附加(
        &self,
        request: &ExpressionRequest,
        文件: &附加产物,
    ) -> Result<PathBuf, ExpressionError> {
        std::fs::create_dir_all(&self.assets_dir)
            .map_err(|e| ExpressionError::Io(format!("创建资产目录失败：{e}")))?;

        let 文件名 = format!("{}-{}", request.artifact_id, 文件.文件名);
        let 路径 = self.assets_dir.join(文件名);
        std::fs::write(&路径, &文件.内容)
            .map_err(|e| ExpressionError::Io(format!("写入附加产物失败：{e}")))?;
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
    ///    产物不该被记下来（`docs/kernel.md` §2.3.3）。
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
