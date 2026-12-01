//! 首页命令：把工作台要展示的东西汇总给界面。
//!
//! 依据 `ui.md` §4.1：首页展示数字人身份、运行状态、关键数据、
//! 最近活动与常用功能入口。
//!
//! 每个命令分两层：带 `#[tauri::command]` 的薄壳只负责取状态，
//! 真正的逻辑在 `*_of(&AppState)` 里。

use serde::Serialize;
use tauri::State;
use vp_application::services::home::HomeService;
use vp_domain::ports::{
    ArtifactRepository, ConversationRepository, EvaluationRepository, KnowledgeRepository,
    PersonRepository, ReleaseRepository,
};
use crate::AppState;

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

/// 读出首页概览。
#[tauri::command]
pub fn get_home_overview(state: State<'_, AppState>) -> Result<HomeOverviewDto, String> {
    get_home_overview_of(&state)
}

/// 读出首页概览。
pub fn get_home_overview_of(state: &AppState) -> Result<HomeOverviewDto, String> {
    let people = state.people.lock().map_err(|_| "数字人仓储不可用".to_string())?;
    let conversations = state
        .conversations
        .lock()
        .map_err(|_| "会话仓储不可用".to_string())?;
    let knowledge = state.knowledge.lock().map_err(|_| "知识仓储不可用".to_string())?;
    let artifacts = state.artifacts.lock().map_err(|_| "产物仓储不可用".to_string())?;
    let releases = state
        .releases
        .lock()
        .map_err(|_| "发布记录仓储不可用".to_string())?;
    let evaluations = state
        .evaluations
        .lock()
        .map_err(|_| "评测仓储不可用".to_string())?;

    let 服务 = HomeService::new(
        &*people,
        &*conversations,
        &*knowledge,
        &*artifacts,
        &*releases,
        &*evaluations,
    );
    let 概览 = 服务
        .overview(&state.instance.person_id)
        .map_err(|错误| 错误.to_string())?;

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

// 让未使用告警闭嘴：仓储 trait 在这里出现是为了说明用法。
#[allow(dead_code)]
fn 用到仓储_trait(
    _: &dyn PersonRepository,
    _: &dyn ConversationRepository,
    _: &dyn KnowledgeRepository,
    _: &dyn ArtifactRepository,
    _: &dyn ReleaseRepository,
    _: &dyn EvaluationRepository,
) {
}
