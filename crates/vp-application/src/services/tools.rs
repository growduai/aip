//! 智能体可用的工具。
//!
//! 工具是编排层给智能体装的外部能力：知识检索、产物生成。
//! 智能体运行时只认工具接口，不认具体实现
//! （`docs/kernel.md` §8.1 约束 3）。

use std::path::PathBuf;

use vp_agent_runtime::{Tool, ToolContext, ToolError, ToolOutput};
use vp_domain::artifact::KnowledgeClaimRef;
use vp_domain::knowledge::SearchQuery;
use vp_domain::ports::{ArtifactRepository, EmbeddingRepository, KnowledgeSearchRepository};
use vp_expression_runtime::{AssetBundle, ExpressionRequest, ExpressionRuntime};
use vp_provider::embedding::EmbeddingAdapter;
use vp_provider::rerank::RerankAdapter;
use vp_provider::ModelAdapter;

/// 知识检索工具。
///
/// 检索是只读的：同样的查询重跑不会造成额外副作用，
/// 所以它带幂等键，恢复时可以放心重来。
pub struct 知识检索工具<'a> {
    search: &'a dyn KnowledgeSearchRepository,
    /// 向量仓储。没挂上就只走关键词那路。
    embeddings: Option<&'a dyn EmbeddingRepository>,
    /// 嵌入模型。没挂上就没有向量。
    embedding: Option<&'a dyn EmbeddingAdapter>,
    /// 重排器。没挂上就没有精排。
    rerank: Option<&'a dyn RerankAdapter>,
}

impl<'a> 知识检索工具<'a> {
    pub fn new(search: &'a dyn KnowledgeSearchRepository) -> Self {
        Self {
            search,
            embeddings: None,
            embedding: None,
            rerank: None,
        }
    }

    /// 挂上向量那路。
    ///
    /// 对话与创作里的检索要跟知识页的检索**一样**：
    /// 否则同一个问题，知识页查得到、聊天里查不到。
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
    ///
    /// 对话里的检索要跟知识页的检索**一样**：知识页精排了，聊天里
    /// 没精排，同一个问题两个地方给的答案就不一样。
    pub fn with_rerank(mut self, rerank: &'a dyn RerankAdapter) -> Self {
        self.rerank = Some(rerank);
        self
    }
}

impl Tool<'_> for 知识检索工具<'_> {
    fn name(&self) -> &str {
        // 名字只有一处定义：目录里那份。改了名字，两边一起改。
        vp_domain::skill::tool::知识检索工具名
    }

    fn idempotency_key(&self, input: &str) -> Option<String> {
        Some(format!("knowledge.search:{input}"))
    }

    fn invoke(
        &self,
        input: &str,
        context: &ToolContext<'_>,
    ) -> Result<ToolOutput, ToolError> {
        // 知识范围：用户选了就只检索这些分类，没选就什么都不限。
        let query = SearchQuery::for_retrieval(&context.request.person_id, input)
            .with_knowledge_types(context.request.knowledge_scope.clone());
        let hits = crate::services::retrieval::混合检索(
            self.search,
            self.embeddings,
            self.embedding,
            self.rerank,
            &query,
        )
        .map_err(|e| ToolError::Failed {
            name: "knowledge.search".to_string(),
            reason: e.to_string(),
        })?;

        let mut 片段: Vec<String> = Vec::new();
        let mut 引用: Vec<KnowledgeClaimRef> = Vec::new();
        for hit in &hits {
            片段.push(format!("【{}】{}", hit.title, hit.content));
            引用.push(KnowledgeClaimRef {
                knowledge_id: hit.knowledge_id.clone(),
                chunk_id: Some(hit.chunk_id.clone()),
                source_uri: Some(hit.source_uri.clone()),
            });
        }

        Ok(ToolOutput {
            output: 片段.join("\n"),
            claim_refs: 引用,
        })
    }
}

/// 产物生成工具。
///
/// 生成走表达运行时：内容落盘到资产目录，并记下产物与溯源。
pub struct 生成工具<'a> {
    provider: &'a dyn ModelAdapter,
    artifacts: &'a dyn ArtifactRepository,
    assets_dir: PathBuf,
}

impl<'a> 生成工具<'a> {
    pub fn new(
        provider: &'a dyn ModelAdapter,
        artifacts: &'a dyn ArtifactRepository,
        assets_dir: impl Into<PathBuf>,
    ) -> Self {
        Self {
            provider,
            artifacts,
            assets_dir: assets_dir.into(),
        }
    }
}

impl Tool<'_> for 生成工具<'_> {
    fn name(&self) -> &str {
        vp_domain::skill::tool::生成工具名
    }

    fn invoke(
        &self,
        input: &str,
        context: &ToolContext<'_>,
    ) -> Result<ToolOutput, ToolError> {
        let request = ExpressionRequest {
            person_id: context.request.person_id.clone(),
            provider_id: context.request.provider_id.clone(),
            task_id: Some(context.request.task_id.clone()),
            // **产物标识带唯一后缀**：同一个任务重跑一次，
            // 标识与文件位置都得是新的——旧的那件不许被悄悄改写
            // （`docs/kernel.md` §7.5）。
            artifact_id: format!(
                "{}-artifact-{}",
                context.request.task_id,
                uuid::Uuid::new_v4()
            ),
            title: None,
            persona_release_id: Some(context.persona.persona_release_id.clone()),
            knowledge_snapshot_id: Some(context.request.knowledge_snapshot_id.clone()),
            memory_selection: None,
            skill_version_id: context
                .request
                .skill_versions
                .first()
                .map(|s| s.skill_id.clone()),
            prompt_template_version: Some(context.request.prompt_template_version.clone()),
            model_id: context.request.model_id.clone(),
            system_prompt: context.system_prompt.to_string(),
            user_prompt: input.to_string(),
            context: context.history.to_vec(),
            parameters: context.request.parameters.clone(),
            claim_refs: context.claim_refs.to_vec(),
            // 对话回复是单体模态：没有共享的内容中间层。
            ir: None,
            assets: AssetBundle::default(),
            scopes: Vec::new(),
        };

        let 结局 = ExpressionRuntime::new(self.provider, self.artifacts, &self.assets_dir)
            .express(request)
            .map_err(|e| ToolError::Failed {
                name: "expression.generate".to_string(),
                reason: e.to_string(),
            })?;

        Ok(ToolOutput {
            output: 结局.content,
            claim_refs: 结局.provenance.claim_refs,
        })
    }
}

/// 造一个浏览网页的执行器工具。
///
/// **通道是内置的**：用户自定义通道是「用户自定义工具」那一顺位的事。
///
/// 权限查注册表（用户改过的地方）与调用方技能的权限；成败都留审计。
/// 详见 `docs/kernel.md` §2.9.1。
pub fn 浏览网页工具<'a>(
    注册表: Option<&'a dyn vp_domain::ports::ToolRepository>,
    技能: Option<&'a dyn vp_domain::ports::SkillRepository>,
    审计: Option<&'a dyn vp_domain::ports::AuditRepository>,
) -> crate::services::executor::执行器工具<'a> {
    let mut 工具 = crate::services::executor::执行器工具::new(Box::new(
        vp_executor_runtime::web::浏览网页通道::new(),
    ));
    if let Some(注册表) = 注册表 {
        工具 = 工具.with_registry(注册表);
    }
    if let Some(技能) = 技能 {
        工具 = 工具.with_skills(技能);
    }
    if let Some(审计) = 审计 {
        工具 = 工具.with_audit(审计);
    }
    工具
}

/// 造一个用户自定义工具的执行器工具。
///
/// **一样过五道闸**：权限、配额、人工确认、超时、审计。
/// 用户工具在注册表里留了一行——权限闸与配额闸查的就是它
/// （`docs/kernel.md` §2.9.1）。
pub fn 用户工具执行器<'a>(
    通道: vp_executor_runtime::user::用户工具通道,
    注册表: Option<&'a dyn vp_domain::ports::ToolRepository>,
    技能: Option<&'a dyn vp_domain::ports::SkillRepository>,
    审计: Option<&'a dyn vp_domain::ports::AuditRepository>,
) -> crate::services::executor::执行器工具<'a> {
    let mut 工具 = crate::services::executor::执行器工具::new(Box::new(通道));
    if let Some(注册表) = 注册表 {
        工具 = 工具.with_registry(注册表);
    }
    if let Some(技能) = 技能 {
        工具 = 工具.with_skills(技能);
    }
    if let Some(审计) = 审计 {
        工具 = 工具.with_audit(审计);
    }
    工具
}
