//! 首页命令：把工作台要展示的东西汇总给界面。
//!
//! 依据 `docs/ui.md` §4.1：首页展示数字人身份、运行状态、关键数据、
//! 最近活动与常用功能入口。
//!
//! 汇总的规则在 `vp_application::services::home`（服务层）；
//! 这一层只负责把它算出来的结果摆成前后端之间的词汇。

use serde::Serialize;
use crate::services::home::HomeService;
use vp_domain::ports::{
    ArtifactRepository, ConversationRepository, EvaluationRepository, MemoryRepository, KnowledgeRepository,
    PersonRepository, ReleaseRepository,
};

/// 最近活动里的一条。
#[derive(Debug, Clone, Serialize)]
pub struct HomeActivityDto {
    /// 活动类别：`persona` / `knowledge` / `conversation` / `artifact`。
    pub kind: String,
    /// 这一条是什么。
    pub title: String,
    /// 什么时候发生的。
    pub happened_at: String,
}

/// 首页概览。
#[derive(Debug, Clone, Serialize)]
pub struct HomeOverviewDto {
    /// 数字人标识。
    pub person_id: String,
    /// 显示名。
    pub display_name: String,
    /// 定位。
    pub positioning: String,
    /// 对话次数。
    pub conversation_count: usize,
    /// 知识条目数。
    pub knowledge_count: usize,
    /// 创作产物数。
    pub artifact_count: usize,
    /// 成长评分：评测的门禁通过率。没评测过就是空。
    pub growth_score: Option<f64>,
    /// 成长趋势：逐次评测的通过与否，按从旧到新排。
    pub growth_trend: Vec<f64>,
    /// 最近活动，按时间倒序。
    pub activities: Vec<HomeActivityDto>,
}

/// 首页命令。
///
/// 依赖一次带齐：首页是「读」的汇总，不改任何东西。
pub struct 首页命令<'a> {
    people: &'a dyn PersonRepository,
    conversations: &'a dyn ConversationRepository,
    knowledge: &'a dyn KnowledgeRepository,
    artifacts: &'a dyn ArtifactRepository,
    releases: &'a dyn ReleaseRepository,
    evaluations: &'a dyn EvaluationRepository,
    memories: &'a dyn MemoryRepository,
}

impl<'a> 首页命令<'a> {
    /// 造一个首页命令。
    pub fn new(
        people: &'a dyn PersonRepository,
        conversations: &'a dyn ConversationRepository,
        knowledge: &'a dyn KnowledgeRepository,
        artifacts: &'a dyn ArtifactRepository,
        releases: &'a dyn ReleaseRepository,
        evaluations: &'a dyn EvaluationRepository,
        memories: &'a dyn MemoryRepository,
    ) -> Self {
        Self {
            people,
            conversations,
            knowledge,
            artifacts,
            releases,
            evaluations,
            memories,
        }
    }

    /// 读出首页概览。
    pub fn 读出概览(&self, person_id: &str) -> Result<HomeOverviewDto, String> {
        let 服务 = HomeService::new(
            self.people,
            self.conversations,
            self.knowledge,
            self.artifacts,
            self.releases,
            self.evaluations,
            self.memories,
        );
        let 概览 = 服务.overview(person_id).map_err(|错误| 错误.to_string())?;

        Ok(HomeOverviewDto {
            person_id: 概览.person_id,
            display_name: 概览.display_name,
            positioning: 概览.positioning,
            conversation_count: 概览.conversation_count,
            knowledge_count: 概览.knowledge_count,
            artifact_count: 概览.artifact_count,
            growth_score: 概览.growth_score,
            growth_trend: 概览.growth_trend,
            activities: 概览
                .activities
                .into_iter()
                .map(|活动| HomeActivityDto {
                    kind: 活动.kind.as_str().to_string(),
                    title: 活动.title,
                    happened_at: 活动.happened_at.to_rfc3339(),
                })
                .collect(),
        })
    }
}
