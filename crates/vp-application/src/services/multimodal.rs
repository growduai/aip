//! 多模态表达服务。
//!
//! 依据 `kernel.md` §13.6：一次表达要能产出多种模态，
//! 它们**共享同一人格版本与同一份内容中间层**（Content IR）。
//! 共享不是嘴上说说：所有产物都记着同一个 `content_ir_id`，
//! 而那份 IR 落在磁盘上，谁都能翻出来看。
//!
//! **IR 的语义骨架由规则拼装**：本机的供应方是 mock，
//! 它不会写结构化内容。用户要求是标题与导语，
//! 检索到的知识条目是段落。接真实供应方之后，
//! 这一步由模型产出结构化 IR，规则构建器退化为兜底。

use std::collections::BTreeMap;

use vp_agent_runtime::system_prompt;
use vp_domain::artifact::{Artifact, KnowledgeClaimRef, Modality, Provenance};
use vp_domain::content_ir::{ContentIr, IrSection};
use vp_domain::expression_asset::{IdentityAsset, IdentityAssetKind};
use vp_domain::knowledge::SearchQuery;
use vp_domain::ports::{IdentityAssetRepository, RepositoryError};
use vp_expression_runtime::adapters::{ImageAdapter, TextAdapter, VideoAdapter, VoiceAdapter};
use vp_expression_runtime::{
    AssetBundle, ExpressionError, ExpressionRequest, ExpressionRuntime, ModalityAdapter,
};
use vp_persona_runtime::PersonaError;

use crate::services::chat::new_id;
use crate::services::env::ExecutionEnv;

/// 多模态表达错误。
#[derive(Debug, thiserror::Error)]
pub enum MultimodalError {
    #[error("仓储操作失败：{0}")]
    Repository(#[from] RepositoryError),

    #[error("表达运行时错误：{0}")]
    Expression(#[from] ExpressionError),

    #[error("人格运行时错误：{0}")]
    Persona(#[from] PersonaError),

    #[error("内容中间层不合法：{0}")]
    Ir(#[from] vp_domain::content_ir::IrError),

    #[error("要求为空")]
    EmptyInput,

    #[error("没有这一模态的适配器：{0}")]
    UnsupportedModality(String),
}

/// 一次多模态表达的要求。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultimodalRequest {
    /// 产物属于谁。
    pub person_id: String,
    /// 产出这些产物的任务。
    pub task_id: Option<String>,
    /// 用户的要求：文章的标题与导语都从这里来。
    pub input: String,
    /// 要产出哪些模态。
    pub modalities: Vec<Modality>,
    /// 本次表达的使用范围。
    ///
    /// 授权检查按它判禁止范围：这次要往哪儿发、发给谁，
    /// 都在范围里写着。
    pub scopes: Vec<String>,
}

/// 一次多模态表达的结果。
#[derive(Debug, Clone, PartialEq)]
pub struct MultimodalOutcome {
    /// 共享的内容中间层。
    pub ir: ContentIr,
    /// 产出的产物。
    pub artifacts: Vec<Artifact>,
    /// 每个产物的溯源。
    pub provenance: Vec<Provenance>,
}

/// 多模态表达服务。
pub struct MultimodalService<'a> {
    env: &'a ExecutionEnv<'a>,
    identity_assets: &'a dyn IdentityAssetRepository,
}

impl<'a> MultimodalService<'a> {
    /// 绑定执行环境与身份资产仓储。
    pub fn new(
        env: &'a ExecutionEnv<'a>,
        identity_assets: &'a dyn IdentityAssetRepository,
    ) -> Self {
        Self {
            env,
            identity_assets,
        }
    }

    /// 表达一次：从同一份内容中间层出发，产出多个模态。
    ///
    /// 顺序有讲究：先建 IR 并落盘，再逐个模态表达。
    /// 中间哪一个模态被授权拦下来，已经产出的那些照样算数——
    /// 它们各有各的出处，不会因为后一个失败就白做。
    pub fn express(
        &self,
        request: MultimodalRequest,
    ) -> Result<MultimodalOutcome, MultimodalError> {
        if request.input.trim().is_empty() {
            return Err(MultimodalError::EmptyInput);
        }
        if request.modalities.is_empty() {
            return Err(MultimodalError::EmptyInput);
        }

        // 人格版本要冻结：这次表达用的是哪一版人格，之后不能变。
        let 人格 = self.env.persona.load_active(&request.person_id, "multimodal")?;
        let 提示 = system_prompt(&人格);
        let 知识快照 = self
            .env
            .freeze_knowledge_snapshot(&request.person_id, &new_id("ks"))?;

        let (ir, 引用) = self.构建中间层(&request)?;
        let 资产 = self.资产束()?;

        // IR 先落盘：产物要指回它，磁盘上也得摸得着。
        let runtime = ExpressionRuntime::new(self.env.provider, self.env.artifacts, &self.env.assets_dir);
        runtime.save_content_ir(&ir)?;

        let mut 产物 = Vec::new();
        let mut 溯源 = Vec::new();
        for 模态 in &request.modalities {
            let 适配器 = 适配器(模态)?;
            let runtime = ExpressionRuntime::new(
                self.env.provider,
                self.env.artifacts,
                &self.env.assets_dir,
            )
            .with_adapter(适配器);

            let 结局 = runtime.express(ExpressionRequest {
                person_id: request.person_id.clone(),
                provider_id: self.env.provider.provider_id().to_string(),
                task_id: request.task_id.clone(),
                artifact_id: format!("{}-{}", new_id("art"), 模态.as_str()),
                title: Some(ir.title.clone()),
                persona_release_id: Some(人格.persona_release_id.clone()),
                knowledge_snapshot_id: Some(知识快照.clone()),
                memory_selection: None,
                skill_version_id: None,
                prompt_template_version: Some(crate::services::env::创作模板版本.to_string()),
                model_id: 模型标识(self.env.provider, *模态),
                system_prompt: 提示.clone(),
                user_prompt: String::new(),
                context: Vec::new(),
                parameters: Default::default(),
                claim_refs: 引用.clone(),
                ir: Some(ir.clone()),
                assets: 资产.clone(),
                scopes: request.scopes.clone(),
            })?;

            产物.push(结局.artifact);
            溯源.push(结局.provenance);
        }

        Ok(MultimodalOutcome {
            ir,
            artifacts: 产物,
            provenance: 溯源,
        })
    }

    /// 构建内容中间层。
    ///
    /// 规则拼装：用户要求是标题与导语，检索到的知识条目是段落。
    /// 段落的关键点取切片里的头两句——那是嘴上该说的话。
    fn 构建中间层(
        &self,
        request: &MultimodalRequest,
    ) -> Result<(ContentIr, Vec<KnowledgeClaimRef>), MultimodalError> {
        let 命中 = self
            .env
            .knowledge_search
            .search(&SearchQuery::new(&request.person_id, &request.input))?;

        let mut 段落 = Vec::new();
        let mut 引用 = Vec::new();
        for 命中项 in 命中.iter().take(5) {
            段落.push(IrSection::new(
                命中项.title.clone(),
                命中项.content.trim().to_string(),
                关键点(&命中项.content),
            ));
            引用.push(KnowledgeClaimRef {
                knowledge_id: 命中项.knowledge_id.clone(),
                chunk_id: Some(命中项.chunk_id.clone()),
                source_uri: Some(命中项.source_uri.clone()),
            });
        }

        let ir = ContentIr::new(
            new_id("ir"),
            标题(&request.input),
            request.input.trim().to_string(),
            段落,
            String::new(),
        )?;

        Ok((ir, 引用))
    }

    /// 取出这次要用的身份资产：声音与视觉各取当前版本。
    fn 资产束(&self) -> Result<AssetBundle, MultimodalError> {
        Ok(AssetBundle {
            voice: 当前资产(
                &self
                    .identity_assets
                    .list_assets(Some(IdentityAssetKind::Voice))?,
            ),
            visual: 当前资产(
                &self
                    .identity_assets
                    .list_assets(Some(IdentityAssetKind::Visual))?,
            ),
        })
    }
}

/// 这一模态用哪个适配器。
fn 适配器(模态: &Modality) -> Result<Box<dyn ModalityAdapter>, MultimodalError> {
    match 模态 {
        Modality::Text => Ok(Box::new(TextAdapter)),
        Modality::Audio => Ok(Box::new(VoiceAdapter)),
        Modality::Image => Ok(Box::new(ImageAdapter)),
        Modality::Video => Ok(Box::new(VideoAdapter)),
        其他 => Err(MultimodalError::UnsupportedModality(其他.as_str().to_string())),
    }
}

/// 这一模态用哪个模型。
///
/// 模型标识要来自供应方：调用方随口填一个，
/// 产物溯源里的「用了哪个模型」就是假的（`kernel.md` §2.3.3）。
fn 模型标识(provider: &dyn vp_provider::ModelAdapter, 模态: Modality) -> String {
    let 模型列表 = provider.models();
    模型列表
        .iter()
        .find(|模型| 模型.modalities.contains(&模态))
        .or_else(|| 模型列表.first())
        .map(|模型| 模型.model_id.clone())
        .unwrap_or_else(|| provider.provider_id().to_string())
}

/// 挑出当前该用的那个资产：同一标识取最高版本。
fn 当前资产(资产: &[IdentityAsset]) -> Option<IdentityAsset> {
    let mut 按标识: BTreeMap<&str, &IdentityAsset> = BTreeMap::new();
    for 项 in 资产 {
        按标识
            .entry(项.asset_id.as_str())
            .and_modify(|已有| {
                if 项.version > 已有.version {
                    *已有 = 项;
                }
            })
            .or_insert(项);
    }
    按标识.into_values().next().cloned()
}

/// 标题：用户要求去掉开头的客套，截到四十字。
///
/// 规则拼装的标题谈不上漂亮，但它是确定的：
/// 同样的要求永远得到同样的标题，产物摘要才有意义。
fn 标题(输入: &str) -> String {
    let 去前缀 = 输入.trim();
    let 截断: String = 去前缀.chars().take(40).collect();
    if 截断.is_empty() {
        "未命名作品".to_string()
    } else {
        截断
    }
}

/// 关键点：切片内容里的头两句。
fn 关键点(内容: &str) -> Vec<String> {
    内容
        .split(['。', '！', '？', '\n'])
        .map(|句| 句.trim())
        .filter(|句| !句.is_empty())
        .take(2)
        .map(|句| 句.to_string())
        .collect()
}
