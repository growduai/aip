//! 首页服务：把工作台要展示的东西汇总到一处。
//!
//! 依据 `docs/ui.md` §4.1：首页展示数字人身份、运行状态、关键数据、
//! 最近活动与常用功能入口。
//!
//! 这一层只做汇总与排序，不改任何东西——工作台是**读**视图，
//! 看见的数必须是库里真有的数。

use chrono::{DateTime, Utc};
use vp_domain::memory::{MemoryFilter, MemoryStatus};
use vp_domain::ports::{
    ArtifactRepository, ConversationRepository, EvaluationRepository, KnowledgeRepository,
    MemoryRepository, PersonRepository, ReleaseRepository, RepositoryError,
};

use crate::services::governance::通过率与趋势;

/// 最近活动里的一条。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HomeActivity {
    /// 活动类别。
    pub kind: ActivityKind,
    /// 这一条是什么。
    pub title: String,
    /// 什么时候发生的。
    pub happened_at: DateTime<Utc>,
}

/// 活动类别。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityKind {
    /// 人格更新。
    Persona,
    /// 知识导入。
    Knowledge,
    /// 对话记录。
    Conversation,
    /// 创作产物。
    Artifact,
    /// 确认过的长期记忆。
    Memory,
}

impl ActivityKind {
    /// 稳定标识，供前端与持久化使用。
    pub fn as_str(&self) -> &'static str {
        match self {
            ActivityKind::Persona => "persona",
            ActivityKind::Knowledge => "knowledge",
            ActivityKind::Conversation => "conversation",
            ActivityKind::Artifact => "artifact",
            ActivityKind::Memory => "memory",
        }
    }
}

/// 首页概览。
#[derive(Debug, Clone, PartialEq)]
pub struct HomeOverview {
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
    /// 成长评分：评测的门禁通过率。没评测过就没有。
    pub growth_score: Option<f64>,
    /// 成长趋势：逐次评测的通过与否，按从旧到新排。
    pub growth_trend: Vec<f64>,
    /// 最近活动，按时间倒序。
    pub activities: Vec<HomeActivity>,
}

/// 首页服务。
pub struct HomeService<'a> {
    people: &'a dyn PersonRepository,
    conversations: &'a dyn ConversationRepository,
    knowledge: &'a dyn KnowledgeRepository,
    artifacts: &'a dyn ArtifactRepository,
    releases: &'a dyn ReleaseRepository,
    evaluations: &'a dyn EvaluationRepository,
    memories: &'a dyn MemoryRepository,
}

impl<'a> HomeService<'a> {
    /// 装配首页服务。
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

    /// 汇总某个数字人的首页概览。
    pub fn overview(&self, person_id: &str) -> Result<HomeOverview, RepositoryError> {
        let person = self.people.get_person(person_id)?;

        let 会话列表 = self.conversations.list_conversations(person_id)?;
        let 知识列表 = self
            .knowledge
            .list_items(person_id, &vp_domain::knowledge::KnowledgeFilter::new())?;
        let 产物列表 = self.artifacts.list_artifacts(person_id, None)?;
        let 发布列表 = self.releases.list_releases(person_id)?;
        let 评测列表 = self.evaluations.list_evaluations(person_id)?;

        let mut 活动: Vec<HomeActivity> = Vec::new();
        for 会话 in &会话列表 {
            活动.push(HomeActivity {
                kind: ActivityKind::Conversation,
                title: 会话
                    .title
                    .clone()
                    .unwrap_or_else(|| 会话.conversation_id.clone()),
                happened_at: 会话.updated_at,
            });
        }
        for 知识 in &知识列表 {
            活动.push(HomeActivity {
                kind: ActivityKind::Knowledge,
                title: 知识.title.clone(),
                happened_at: 知识.updated_at,
            });
        }
        for 产物 in &产物列表 {
            活动.push(HomeActivity {
                kind: ActivityKind::Artifact,
                title: 产物
                    .title
                    .clone()
                    .unwrap_or_else(|| 产物.artifact_id.clone()),
                happened_at: 产物.created_at,
            });
        }
        for 发布 in &发布列表 {
            活动.push(HomeActivity {
                kind: 发布类别(发布.kind),
                title: format!("{}已发布", 发布类别名(发布.kind)),
                happened_at: 发布.created_at,
            });
        }
        // **创建数字人也是一条活动**：v_people 行的 created_at 就是
        // 「创建」这件事的事实来源——upsert 分不清新建与更新，
        // 创建时间分得清。
        if let Some(人) = &person {
            活动.push(HomeActivity {
                kind: ActivityKind::Persona,
                title: "数字人已创建".to_string(),
                happened_at: 人.created_at,
            });
        }
        // **确认过的记忆才算「写入」**：候选还待人工点头，
        // 把候选摆上活动列表，等于让没写入的东西看着像已经在了。
        let 记忆列表 = self.memories.list_items(
            person_id,
            &MemoryFilter {
                status: Some(MemoryStatus::Confirmed),
                ..MemoryFilter::new()
            },
        )?;
        for 记忆 in &记忆列表 {
            活动.push(HomeActivity {
                kind: ActivityKind::Memory,
                title: "记忆已写入".to_string(),
                happened_at: 记忆.updated_at,
            });
        }

        // 最近的在前面；一样新时按类别排，让同一批的顺序稳定。
        活动.sort_by(|左, 右| {
            右.happened_at
                .cmp(&左.happened_at)
                .then_with(|| 左.kind.as_str().cmp(右.kind.as_str()))
        });
        活动.truncate(最近活动条数);

        // 成长评分取评测的**门禁通过率**：过了就是过，没过就是没过。
        // 不是最近一次的分数——分数是这一次打了多少分，通过率是
        // 「有没有过」，两件事不能混（`docs/ui.md` §4.1.3、§4.7.5）。
        let (成长评分, 成长趋势) = 通过率与趋势(&评测列表);

        Ok(HomeOverview {
            person_id: person_id.to_string(),
            display_name: person
                .as_ref()
                .map(|人| 人.display_name.clone())
                .unwrap_or_default(),
            positioning: person
                .as_ref()
                .map(|人| 人.positioning.clone())
                .unwrap_or_default(),
            conversation_count: 会话列表.len(),
            knowledge_count: 知识列表.len(),
            artifact_count: 产物列表.len(),
            growth_score: 成长评分,
            growth_trend: 成长趋势,
            activities: 活动,
        })
    }
}

/// 最近活动最多带多少条。
const 最近活动条数: usize = 8;

/// 发布记录算哪一类活动。
fn 发布类别(种类: vp_domain::governance::ReleaseKind) -> ActivityKind {
    match 种类 {
        vp_domain::governance::ReleaseKind::Persona => ActivityKind::Persona,
        vp_domain::governance::ReleaseKind::Knowledge => ActivityKind::Knowledge,
        vp_domain::governance::ReleaseKind::Skill => ActivityKind::Artifact,
    }
}

/// 发布种类的中文名。
fn 发布类别名(种类: vp_domain::governance::ReleaseKind) -> &'static str {
    match 种类 {
        vp_domain::governance::ReleaseKind::Persona => "人格",
        vp_domain::governance::ReleaseKind::Knowledge => "知识",
        vp_domain::governance::ReleaseKind::Skill => "技能",
    }
}
