//! 执行环境：跑一次任务需要的全部依赖。
//!
//! 编排层通过接口协作，不直接依赖具体存储实现
//! （`docs/kernel.md` §8.1 约束 3）。依赖由桌面壳这个组合根注入。

use std::path::PathBuf;

use vp_agent_runtime::{PlanStep, StandardPlanner, TaskPlan};
use vp_domain::events::事件发布器;
use vp_domain::knowledge::{KnowledgeFilter, KnowledgeSnapshot};
use vp_domain::task::ToolVersionRef;
use vp_domain::ports::{
    ArtifactRepository, ConversationRepository, EmbeddingRepository, KnowledgeRepository,
    KnowledgeSearchRepository, RepositoryError, TaskRepository, ToolRepository,
    UserToolRepository,
};
use vp_persona_runtime::runtime::PersonaRuntime;
use vp_provider::embedding::EmbeddingAdapter;
use vp_provider::rerank::RerankAdapter;
use vp_provider::ModelAdapter;
use vp_domain::skill::user_tool::UserTool;

/// 提示模板版本。
///
/// 模板版本要跟着产物一起冻结下来：换模板就是换了一次生成，
/// 产物溯源里要能看出来用的是哪一版。
pub const 对话模板版本: &str = "chat-v1";
pub const 创作模板版本: &str = "studio-v1";

/// 隐私策略版本。
pub const 隐私策略版本: &str = "privacy-v1";

/// 供应方与模型的标识。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capability {
    pub provider_id: String,
    pub model_id: String,
    pub model_version: Option<String>,
}

/// 执行环境。
///
/// 对话与创作共用同一套依赖：人格上下文、任务仓储、产物仓储、
/// 会话仓储、知识仓储与检索、模型供应方、资产目录。
pub struct ExecutionEnv<'a> {
    /// 人格运行时：人格上下文的唯一入口。
    pub persona: &'a PersonaRuntime<'a>,
    /// 任务仓储。
    pub tasks: &'a dyn TaskRepository,
    /// 产物与溯源仓储。
    pub artifacts: &'a dyn ArtifactRepository,
    /// 会话与消息仓储。
    pub conversations: &'a dyn ConversationRepository,
    /// 知识仓储。
    pub knowledge: &'a dyn KnowledgeRepository,
    /// 知识检索仓储。
    pub knowledge_search: &'a dyn KnowledgeSearchRepository,
    /// 多模态供应方：图像、语音、视频走它。
    ///
    /// 真实供应方（MiniMax）只出文本，图像/语音/视频还是本地适配器。
    /// 分成两个供应方，产物溯源里的「用了哪个供应方」才不是假的
    /// （`docs/kernel.md` §2.3.3）。
    pub provider: &'a dyn ModelAdapter,
    /// 文本模态的模型供应方。
    ///
    /// 配了真实供应方就用真的，没配就用本地 mock。
    pub text_provider: &'a dyn ModelAdapter,
    /// 向量仓储：知识切片的向量。
    pub embeddings: Option<&'a dyn EmbeddingRepository>,
    /// 嵌入模型：把文本变成向量。
    pub embedding: Option<&'a dyn EmbeddingAdapter>,
    /// 重排器：把召回的候选重新排一遍。没挂上就没有精排。
    pub rerank: Option<&'a dyn RerankAdapter>,
    /// 工具注册表：查工具的版本，填进执行上下文。
    pub tools: Option<&'a dyn ToolRepository>,
    /// 用户工具仓储：用户自己加的那些工具。
    ///
    /// **用户工具也是执行通道**：它们要注册进运行时，
    /// 技能的工作流才调得到（`docs/kernel.md` §2.9.1）。
    pub user_tools: Option<&'a dyn UserToolRepository>,
    /// 产物落盘的资产目录。
    pub assets_dir: PathBuf,
    /// 事件发布口：任务跑到哪儿了，界面得看得见
    /// （`docs/kernel.md` §9.2）。没挂上就没有事件——
    /// 但那只是界面少了个提示，不影响任务本身。
    pub events: Option<&'a dyn 事件发布器>,
}

impl ExecutionEnv<'_> {
    /// 造一个知识检索工具。
    ///
    /// 环境里挂着向量那路就一起挂上——对话与创作里的检索要跟知识页
    /// 的检索**一样**：否则同一个问题，知识页查得到、聊天里查不到。
    pub fn 知识检索工具(&self) -> crate::services::tools::知识检索工具<'_> {
        let mut 工具 = crate::services::tools::知识检索工具::new(self.knowledge_search);
        if let (Some(仓储), Some(模型)) = (self.embeddings, self.embedding) {
            工具 = 工具.with_embeddings(仓储, 模型);
        }
        if let Some(重排) = self.rerank {
            工具 = 工具.with_rerank(重排);
        }
        工具
    }

    /// 这次执行用到的工具与版本。
    ///
    /// 填进执行上下文的 `tool_versions`——「本次用了哪个工具的哪一版」
    /// 得答得上来（`docs/kernel.md` §2.3.3 同一路要求）。
    ///
    /// 没挂工具注册表就答不上来：宁可空着，也不要编一个版本号。
    pub fn 工具版本(&self, 计划: &TaskPlan) -> Vec<ToolVersionRef> {
        let Some(注册表) = self.tools else {
            return Vec::new();
        };
        let mut 结果: Vec<ToolVersionRef> = Vec::new();
        for 步 in &计划.steps {
            if 结果.iter().any(|已记| 已记.tool_id == 步.tool) {
                continue;
            }
            let Ok(Some(版本)) = 注册表.latest_version(&步.tool) else {
                continue;
            };
            结果.push(ToolVersionRef {
                tool_id: 步.tool.clone(),
                version: 版本.version,
            });
        }
        结果
    }

    /// 这个工具在这个实例里能不能用。
    ///
    /// 注册表里停用的工具不注册进运行时——「停用」得是真的停用，
    /// 不能只是界面上写着一个停用、实际照跑。
    ///
    /// 没挂注册表、或者读不出来，就不拦：宁可照常用，也不要因为
    /// 一次读不到就把整个数字人瘫了。
    pub fn 工具可用(&self, tool_id: &str) -> bool {
        let Some(注册表) = self.tools else {
            return true;
        };
        match 注册表.list_tools(true) {
            Ok(工具们) => 工具们.iter().any(|工具| 工具.tool_id == tool_id),
            Err(_) => true,
        }
    }

    /// 这次执行能调的用户工具。
    ///
    /// **停用的不给**：注册表里停用的用户工具不注册进运行时——
    /// 跟内置工具同一口径（「停用」得是真的停用）。
    pub fn 用户工具(&self) -> Vec<UserTool> {
        let Some(仓储) = self.user_tools else {
            return Vec::new();
        };
        // 读不出来就当没有：宁可少注册几个，也不因为一次读不到
        // 就把整个数字人瘫了（跟 `工具可用` 同一路）。
        let Ok(工具们) = 仓储.list_user_tools() else {
            return Vec::new();
        };
        工具们
            .into_iter()
            .filter(|工具| self.工具可用(&工具.tool_id))
            .collect()
    }

    /// 当前供应方与模型的标识。
    ///
    /// 取供应方自己报的第一款模型：模型标识要来自供应方，
    /// 不能由调用方随口填一个。
    ///
    /// 这里取的是**文本**供应方：对话与创作走的是文本模态。
    pub fn capability(&self) -> Capability {
        let models = self.text_provider.models();
        let model = models.first();
        Capability {
            provider_id: self.text_provider.provider_id().to_string(),
            model_id: model
                .map(|m| m.model_id.clone())
                .unwrap_or_else(|| self.text_provider.provider_id().to_string()),
            model_version: model.and_then(|m| m.model_version.clone()),
        }
    }

    /// 按任务类型给出标准计划。
    ///
    /// 同类任务每次走同一条步骤序列：任务恢复时才能按步骤序号对上号。
    pub fn planner(&self) -> StandardPlanner {
        StandardPlanner::new(创作计划()).with_template("chat", 对话计划())
    }

    /// 冻结当前可用的知识条目，返回快照标识。
    ///
    /// 快照记的是「这次执行能看到哪些知识条目」。
    /// 条目之后被改动、被停用，都不影响已经跑完的那次执行。
    pub fn freeze_knowledge_snapshot(
        &self,
        person_id: &str,
        snapshot_id: &str,
    ) -> Result<String, RepositoryError> {
        let items = self
            .knowledge
            .list_items(person_id, &KnowledgeFilter::new())?;
        let item_ids: Vec<String> = items.into_iter().map(|i| i.knowledge_id).collect();
        let snapshot = KnowledgeSnapshot::new(snapshot_id, person_id, item_ids)
            .expect("快照标识与数字人都不为空");
        self.knowledge.save_snapshot(&snapshot)?;
        Ok(snapshot.snapshot_id)
    }
}

/// 对话计划：先检索知识，再生成回答。
pub fn 对话计划() -> TaskPlan {
    TaskPlan::new(vec![
        PlanStep::new("检索知识", "knowledge.search", "{request}"),
        PlanStep::new("生成回答", "expression.generate", "{request}\n{history}"),
    ])
}

/// 创作计划：先检索知识，再生成产出。
pub fn 创作计划() -> TaskPlan {
    TaskPlan::new(vec![
        PlanStep::new("检索知识", "knowledge.search", "{request}"),
        PlanStep::new("生成产出", "expression.generate", "{request}\n{history}"),
    ])
}
