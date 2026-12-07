//! 执行环境的装配。
//!
//! 组合根是唯一同时依赖编排层与具体存储的地方（`docs/kernel.md` §8.1）：
//! 编排层只认仓储接口，具体实现由这里注入。
//!
//! 一次执行要同时用到任务、产物、会话、知识与人格仓储，
//! 因此这些仓储的锁要一起拿：要么全部拿到，要么一个都拿不到。

use std::sync::MutexGuard;

use vp_application::services::env::ExecutionEnv;
use vp_persona_runtime::runtime::PersonaRuntime;
use vp_storage::repository::{
    OwnedArtifactRepository, OwnedAuditRepository, OwnedConversationRepository,
    OwnedEmbeddingRepository,
    OwnedKnowledgeRepository,
    OwnedKnowledgeSearchRepository, OwnedMemoryRepository, OwnedPersonaRepository,
    OwnedSettingsRepository, OwnedSkillRepository, OwnedTaskRepository, OwnedToolRepository,
    OwnedUserToolRepository,
};

use crate::AppState;

/// 一次执行要用的仓储。
///
/// SQLite 连接是 `Send` 但不是 `Sync`，每个仓储各有一把互斥锁。
/// 拿锁的顺序固定，避免两把锁互相等待。
pub(crate) struct 执行仓储<'a> {
    pub persona: MutexGuard<'a, OwnedPersonaRepository>,
    pub tasks: MutexGuard<'a, OwnedTaskRepository>,
    pub artifacts: MutexGuard<'a, OwnedArtifactRepository>,
    pub conversations: MutexGuard<'a, OwnedConversationRepository>,
    pub knowledge: MutexGuard<'a, OwnedKnowledgeRepository>,
    pub knowledge_search: MutexGuard<'a, OwnedKnowledgeSearchRepository>,
    /// 技能仓储：挑技能要用。
    pub skills: MutexGuard<'a, OwnedSkillRepository>,
    /// 工具仓储：填执行上下文里的工具版本。
    pub tools: MutexGuard<'a, OwnedToolRepository>,
    /// 用户工具仓储：用户自己加的那些工具。
    pub user_tools: MutexGuard<'a, OwnedUserToolRepository>,
    /// 记忆仓储：检索长期记忆要用。
    pub memory: MutexGuard<'a, OwnedMemoryRepository>,
    /// 配置仓储：模型档案要用。
    pub settings: MutexGuard<'a, OwnedSettingsRepository>,
    /// 向量仓储：检索的向量那路要用。
    pub embeddings: MutexGuard<'a, OwnedEmbeddingRepository>,
    /// 审计仓储：执行通道的每次调用都要留痕（`docs/kernel.md` §2.9.1）。
    pub audits: MutexGuard<'a, OwnedAuditRepository>,
}

/// 锁住执行要用的全部仓储。
pub(crate) fn 锁执行仓储(state: &AppState) -> Result<执行仓储<'_>, String> {
    let persona = state.persona.lock().map_err(|_| "人格仓储不可用".to_string())?;
    let tasks = state.tasks.lock().map_err(|_| "任务仓储不可用".to_string())?;
    let artifacts = state
        .artifacts
        .lock()
        .map_err(|_| "产物仓储不可用".to_string())?;
    let conversations = state
        .conversations
        .lock()
        .map_err(|_| "会话仓储不可用".to_string())?;
    let knowledge = state.knowledge.lock().map_err(|_| "知识仓储不可用".to_string())?;
    let knowledge_search = state
        .knowledge_search
        .lock()
        .map_err(|_| "知识检索仓储不可用".to_string())?;
    let skills = state.skills.lock().map_err(|_| "技能仓储不可用".to_string())?;
    let tools = state.tools.lock().map_err(|_| "工具仓储不可用".to_string())?;
    let user_tools = state
        .user_tools
        .lock()
        .map_err(|_| "用户工具仓储不可用".to_string())?;
    let memory = state.memory.lock().map_err(|_| "记忆仓储不可用".to_string())?;
    let settings = state.settings.lock().map_err(|_| "配置仓储不可用".to_string())?;
    let embeddings = state.embeddings.lock().map_err(|_| "向量仓储不可用".to_string())?;
    let audits = state.audits.lock().map_err(|_| "审计仓储不可用".to_string())?;

    Ok(执行仓储 {
        tools,
        user_tools,
        persona,
        tasks,
        artifacts,
        conversations,
        knowledge,
        knowledge_search,
        skills,
        memory,
        settings,
        embeddings,
        audits,
    })
}

/// 建一个绑定在这批仓储上的人格运行时。
///
/// 人格上下文的唯一入口就是人格运行时（`docs/kernel.md` §4.1）：
/// 执行链路想拿人格，只能经过它。
pub(crate) fn 人格运行时<'a>(仓储: &'a 执行仓储<'a>) -> PersonaRuntime<'a> {
    PersonaRuntime::new(&*仓储.persona)
}

/// 把这批仓储组装成执行环境。
pub(crate) fn 组装环境<'a>(
    仓储: &'a 执行仓储<'a>,
    人格: &'a PersonaRuntime<'a>,
    state: &'a AppState,
) -> ExecutionEnv<'a> {
    ExecutionEnv {
        persona: 人格,
        tasks: &*仓储.tasks,
        artifacts: &*仓储.artifacts,
        conversations: &*仓储.conversations,
        knowledge: &*仓储.knowledge,
        knowledge_search: &*仓储.knowledge_search,
        provider: &state.provider,
        text_provider: &*state.text_provider,
        embeddings: Some(&*仓储.embeddings),
        embedding: Some(&*state.embedding),
        rerank: state.rerank.as_deref(),
        tools: Some(&*仓储.tools),
        user_tools: Some(&*仓储.user_tools),
        assets_dir: state.assets_dir.clone(),
        // 事件发布口挂上：任务跑到第几步，界面得看得见
        // （`docs/kernel.md` §9.2）。
        events: Some(&*state.events),
    }
}
