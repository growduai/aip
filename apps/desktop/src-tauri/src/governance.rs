//! 治理命令：Tauri 适配层。
//!
//! 业务规则在 `vp_application::commands::governance`（`docs/kernel.md` §9）。
//!
//! 每个命令分两层：带 `#[tauri::command]` 的薄壳只负责取状态，
//! 真正的逻辑在 `*_of(&AppState)` 里——后者可以被测试直接调用
//! （Tauri 的 `State` 没有公开构造方式）。

use tauri::State;
use vp_application::commands::governance::{治理仓储, 治理命令};
use vp_application::events::事件发布器;
use vp_application::services::governance::技能发布结果;
use vp_domain::feedback::{FeedbackCategory, FeedbackEvent, FeedbackSource};
use vp_domain::governance::{
    AuditEvent, ChangeProposal, Evaluation, ProposalOperation, ProposalStatus, ReleaseRecord,
};
use vp_domain::persona::PersonaRelease;
use vp_storage::repository::{
    OwnedArtifactRepository,
    OwnedAuditRepository, OwnedConversationRepository, OwnedEvaluationRepository,
    OwnedFeedbackRepository, OwnedPersonaRepository, OwnedProposalRepository, OwnedReleaseRepository,
    OwnedTaskRepository,
    OwnedSkillRepository, OwnedToolRepository,
};

use crate::AppState;

/// 治理命令的载荷从命令层来——它们就是前后端之间的词汇。
pub use vp_application::commands::governance::{
    DriftReport, EvaluationOutcome, GateItem, GateReport, GovernanceOverview, ReleaseOutcome,
};

// —— 反馈 ——

/// 记录一条反馈。
#[tauri::command]
pub fn record_governance_feedback(
    state: State<'_, AppState>,
    event_type: String,
    source: FeedbackSource,
    text: String,
    actor: Option<String>,
) -> Result<FeedbackEvent, String> {
    record_governance_feedback_of(&state, &event_type, source, &text, actor.as_deref())
}

/// 记录一条反馈。
pub fn record_governance_feedback_of(
    state: &AppState,
    event_type: &str,
    source: FeedbackSource,
    text: &str,
    actor: Option<&str>,
) -> Result<FeedbackEvent, String> {
    let repos = lock(state)?;

    命令(&repos, &*state.events, &state.instance.person_id)
        .记录反馈(event_type, source, text, actor)
        .map_err(to_string)
}

/// 对一条数字人回复提交反馈。
///
/// `docs/ui.md` §4.2.3：每条数字人回复支持有帮助、没有帮助、修改回答、
/// 加入知识库、生成记忆与提交人格改进建议。这里管的是会产生反馈事件的那几个——
/// 有帮助 / 没有帮助 / 修改回答 / 提交人格改进建议。
///
/// 反馈要指回它来自哪条回复、哪次任务：不然它就只是一句话，没有出处
/// （`docs/kernel.md` §2.4.2）。
#[tauri::command]
pub fn submit_answer_feedback(
    state: State<'_, AppState>,
    conversation_id: String,
    message_id: String,
    source: FeedbackSource,
    text: String,
    actor: Option<String>,
) -> Result<FeedbackEvent, String> {
    submit_answer_feedback_of(
        &state,
        &conversation_id,
        &message_id,
        source,
        &text,
        actor.as_deref(),
    )
}

/// 对一条数字人回复提交反馈。
pub fn submit_answer_feedback_of(
    state: &AppState,
    conversation_id: &str,
    message_id: &str,
    source: FeedbackSource,
    text: &str,
    actor: Option<&str>,
) -> Result<FeedbackEvent, String> {
    let repos = lock(state)?;

    命令(&repos, &*state.events, &state.instance.person_id)
        .提交回复反馈(conversation_id, message_id, source, text, actor)
        .map_err(to_string)
}

/// 提交对作品的编辑，产生一条反馈事件。
///
/// 依据 `docs/ui.md` §5.6：作品抽屉支持「编辑并生成反馈」。
/// **编辑不改写原作品**：改写后的内容作为反馈证据留着，
/// 原作品还在（与对话页「修改回答」同一条道理）。
#[tauri::command]
pub fn submit_artifact_feedback(
    state: State<'_, AppState>,
    artifact_id: String,
    text: String,
    actor: Option<String>,
) -> Result<FeedbackEvent, String> {
    submit_artifact_feedback_of(&state, artifact_id, text, actor.as_deref())
}

/// 提交对作品的编辑，产生一条反馈事件。
pub fn submit_artifact_feedback_of(
    state: &AppState,
    artifact_id: String,
    text: String,
    actor: Option<&str>,
) -> Result<FeedbackEvent, String> {
    let repos = lock(state)?;

    命令(&repos, &*state.events, &state.instance.person_id)
        .提交作品反馈(&artifact_id, &text, actor)
        .map_err(to_string)
}

/// 列出反馈。给分类就按分类筛。
#[tauri::command]
pub fn list_governance_feedbacks(
    state: State<'_, AppState>,
    categories: Option<Vec<FeedbackCategory>>,
) -> Result<Vec<FeedbackEvent>, String> {
    list_governance_feedbacks_of(&state, categories)
}

/// 列出反馈。给分类就按分类筛。
pub fn list_governance_feedbacks_of(
    state: &AppState,
    categories: Option<Vec<FeedbackCategory>>,
) -> Result<Vec<FeedbackEvent>, String> {
    let repos = lock(state)?;

    命令(&repos, &*state.events, &state.instance.person_id)
        .列出反馈(categories.as_deref().unwrap_or(&[]))
        .map_err(to_string)
}

/// 人工纠正反馈分类。
#[tauri::command]
pub fn correct_feedback_category(
    state: State<'_, AppState>,
    event_id: String,
    category: FeedbackCategory,
    actor: String,
) -> Result<FeedbackEvent, String> {
    correct_feedback_category_of(&state, &event_id, category, &actor)
}

/// 人工纠正反馈分类。
pub fn correct_feedback_category_of(
    state: &AppState,
    event_id: &str,
    category: FeedbackCategory,
    actor: &str,
) -> Result<FeedbackEvent, String> {
    let repos = lock(state)?;

    命令(&repos, &*state.events, &state.instance.person_id)
        .纠正分类(event_id, category, actor)
        .map_err(to_string)
}

// —— 提案 ——

/// 从一条反馈生成变更提案。
#[tauri::command]
pub fn generate_proposal_from_feedback(
    state: State<'_, AppState>,
    event_id: String,
    rationale: String,
) -> Result<ChangeProposal, String> {
    generate_proposal_from_feedback_of(&state, &event_id, &rationale)
}

/// 从一条反馈生成变更提案。
pub fn generate_proposal_from_feedback_of(
    state: &AppState,
    event_id: &str,
    rationale: &str,
) -> Result<ChangeProposal, String> {
    let repos = lock(state)?;

    命令(&repos, &*state.events, &state.instance.person_id)
        .生成提案(event_id, rationale)
        .map_err(to_string)
}

/// 人工新建一条变更提案。
#[tauri::command]
pub fn create_governance_proposal(
    state: State<'_, AppState>,
    target: String,
    operation: ProposalOperation,
    value: String,
    rationale: String,
    evidence: Option<String>,
) -> Result<ChangeProposal, String> {
    create_governance_proposal_of(&state, &target, operation, &value, &rationale, evidence.as_deref())
}

/// 人工新建一条变更提案。
pub fn create_governance_proposal_of(
    state: &AppState,
    target: &str,
    operation: ProposalOperation,
    value: &str,
    rationale: &str,
    evidence: Option<&str>,
) -> Result<ChangeProposal, String> {
    let repos = lock(state)?;

    命令(&repos, &*state.events, &state.instance.person_id)
        .新建提案(target, operation, value, rationale, evidence)
        .map_err(to_string)
}

/// 列出变更提案。给状态就按状态筛。
#[tauri::command]
pub fn list_governance_proposals(
    state: State<'_, AppState>,
    statuses: Option<Vec<ProposalStatus>>,
) -> Result<Vec<ChangeProposal>, String> {
    list_governance_proposals_of(&state, statuses)
}

/// 列出变更提案。给状态就按状态筛。
pub fn list_governance_proposals_of(
    state: &AppState,
    statuses: Option<Vec<ProposalStatus>>,
) -> Result<Vec<ChangeProposal>, String> {
    let repos = lock(state)?;

    命令(&repos, &*state.events, &state.instance.person_id)
        .列出提案(statuses.as_deref().unwrap_or(&[]))
        .map_err(to_string)
}

/// 提交评测：构建候选 → 跑评测 → 判门禁。
#[tauri::command]
pub fn submit_proposal_evaluation(
    state: State<'_, AppState>,
    proposal_id: String,
) -> Result<EvaluationOutcome, String> {
    submit_proposal_evaluation_of(&state, &proposal_id)
}

/// 提交评测：构建候选 → 跑评测 → 判门禁。
pub fn submit_proposal_evaluation_of(
    state: &AppState,
    proposal_id: &str,
) -> Result<EvaluationOutcome, String> {
    let repos = lock(state)?;

    命令(&repos, &*state.events, &state.instance.person_id).提交评测(proposal_id).map_err(to_string)
}

/// 审批提案。
#[tauri::command]
pub fn approve_governance_proposal(
    state: State<'_, AppState>,
    proposal_id: String,
    approver: String,
) -> Result<ChangeProposal, String> {
    approve_governance_proposal_of(&state, &proposal_id, &approver)
}

/// 审批提案。
pub fn approve_governance_proposal_of(
    state: &AppState,
    proposal_id: &str,
    approver: &str,
) -> Result<ChangeProposal, String> {
    let repos = lock(state)?;

    命令(&repos, &*state.events, &state.instance.person_id)
        .审批提案(proposal_id, approver)
        .map_err(to_string)
}

/// 发布提案。
#[tauri::command]
pub fn publish_governance_proposal(
    state: State<'_, AppState>,
    proposal_id: String,
) -> Result<ReleaseOutcome, String> {
    publish_governance_proposal_of(&state, &proposal_id)
}

/// 发布提案。
pub fn publish_governance_proposal_of(
    state: &AppState,
    proposal_id: &str,
) -> Result<ReleaseOutcome, String> {
    let repos = lock(state)?;

    命令(&repos, &*state.events, &state.instance.person_id).发布提案(proposal_id).map_err(to_string)
}

// —— 评测、发布、回滚 ——

/// 列出评测记录。
#[tauri::command]
pub fn list_governance_evaluations(state: State<'_, AppState>) -> Result<Vec<Evaluation>, String> {
    list_governance_evaluations_of(&state)
}

/// 列出评测记录。
pub fn list_governance_evaluations_of(state: &AppState) -> Result<Vec<Evaluation>, String> {
    let repos = lock(state)?;

    命令(&repos, &*state.events, &state.instance.person_id).列出评测().map_err(to_string)
}

/// 列出发布记录。
#[tauri::command]
pub fn list_governance_releases(state: State<'_, AppState>) -> Result<Vec<ReleaseRecord>, String> {
    list_governance_releases_of(&state)
}

/// 列出发布记录。
pub fn list_governance_releases_of(state: &AppState) -> Result<Vec<ReleaseRecord>, String> {
    let repos = lock(state)?;

    命令(&repos, &*state.events, &state.instance.person_id).列出发布().map_err(to_string)
}

/// 回滚到历史版本。
#[tauri::command]
pub fn rollback_governance_release(
    state: State<'_, AppState>,
    target_release_id: String,
    approved_by: String,
    evaluation_id: String,
) -> Result<PersonaRelease, String> {
    rollback_governance_release_of(&state, &target_release_id, &approved_by, &evaluation_id)
}

/// 回滚到历史版本。
pub fn rollback_governance_release_of(
    state: &AppState,
    target_release_id: &str,
    approved_by: &str,
    evaluation_id: &str,
) -> Result<PersonaRelease, String> {
    let repos = lock(state)?;

    命令(&repos, &*state.events, &state.instance.person_id)
        .回滚发布(target_release_id, approved_by, evaluation_id)
        .map_err(to_string)
}

// —— 漂移与审计 ——

/// 当前生效版本相对锚点的漂移。
#[tauri::command]
pub fn check_persona_drift(state: State<'_, AppState>) -> Result<DriftReport, String> {
    check_persona_drift_of(&state)
}

/// 当前生效版本相对锚点的漂移。
pub fn check_persona_drift_of(state: &AppState) -> Result<DriftReport, String> {
    let repos = lock(state)?;

    命令(&repos, &*state.events, &state.instance.person_id).漂移检查().map_err(to_string)
}

/// 列出审计事件。
#[tauri::command]
pub fn list_governance_audit_events(state: State<'_, AppState>) -> Result<Vec<AuditEvent>, String> {
    list_governance_audit_events_of(&state)
}

/// 列出审计事件。
pub fn list_governance_audit_events_of(state: &AppState) -> Result<Vec<AuditEvent>, String> {
    let repos = lock(state)?;

    命令(&repos, &*state.events, &state.instance.person_id).列出审计().map_err(to_string)
}

/// 人格进化页的概览。
#[tauri::command]
pub fn governance_overview(state: State<'_, AppState>) -> Result<GovernanceOverview, String> {
    governance_overview_of(&state)
}

/// 人格进化页的概览。
pub fn governance_overview_of(state: &AppState) -> Result<GovernanceOverview, String> {
    let repos = lock(state)?;

    命令(&repos, &*state.events, &state.instance.person_id).概览().map_err(to_string)
}

// —— 内部 ——

/// 从一次任务提出「这套做法可以沉淀成技能」的提案。
///
/// **沉淀不自动入库**：提案要人去进化页批准，批准后才能发布
/// （`docs/kernel.md` §4.6 的治理闭环）。
#[tauri::command]
pub fn propose_skill_from_task(
    state: State<'_, AppState>,
    task_id: String,
) -> Result<ChangeProposal, String> {
    propose_skill_from_task_of(&state, &task_id)
}

/// 从一次任务提出「这套做法可以沉淀成技能」的提案。
pub fn propose_skill_from_task_of(
    state: &AppState,
    task_id: &str,
) -> Result<ChangeProposal, String> {
    let repos = lock(state)?;

    命令(&repos, &*state.events, &state.instance.person_id)
        .提出技能提案(task_id)
        .map_err(to_string)
}

/// 发布一条技能提案。
///
/// 与人格提案走**不同的路**：人格那套评的是人格四资产，
/// 技能这套评的是工作流本身。
#[tauri::command]
pub fn publish_skill_proposal(
    state: State<'_, AppState>,
    proposal_id: String,
) -> Result<技能发布结果, String> {
    publish_skill_proposal_of(&state, &proposal_id)
}

/// 发布一条技能提案。
pub fn publish_skill_proposal_of(
    state: &AppState,
    proposal_id: &str,
) -> Result<技能发布结果, String> {
    let repos = lock(state)?;

    命令(&repos, &*state.events, &state.instance.person_id)
        .发布技能提案(proposal_id)
        .map_err(to_string)
}

/// 装配治理命令。
fn 命令<'a>(
    repos: &'a Repos<'_>,
    events: &'a dyn 事件发布器,
    person_id: &str,
) -> 治理命令<'a> {
    治理命令::new(
        治理仓储 {
            feedback: &*repos.feedback,
            proposals: &*repos.proposals,
            evaluations: &*repos.evaluations,
            audits: &*repos.audits,
            releases: &*repos.releases,
            persona: &*repos.persona,
            tasks: &*repos.tasks,
            skills: &*repos.skills,
            tools: &*repos.tools,
            conversations: &*repos.conversations,
            artifacts: &*repos.artifacts,
        },
        person_id,
    )
    .挂上事件(events)
}

/// 锁住治理与人格所需的仓储。
///
/// SQLite 连接是 `Send` 但不是 `Sync`，只能串行访问；命令本身很轻，
/// 持锁时间可以忽略。
struct Repos<'a> {
    conversations: std::sync::MutexGuard<'a, OwnedConversationRepository>,
    artifacts: std::sync::MutexGuard<'a, OwnedArtifactRepository>,
    persona: std::sync::MutexGuard<'a, OwnedPersonaRepository>,
    tasks: std::sync::MutexGuard<'a, OwnedTaskRepository>,
    feedback: std::sync::MutexGuard<'a, OwnedFeedbackRepository>,
    proposals: std::sync::MutexGuard<'a, OwnedProposalRepository>,
    evaluations: std::sync::MutexGuard<'a, OwnedEvaluationRepository>,
    audits: std::sync::MutexGuard<'a, OwnedAuditRepository>,
    releases: std::sync::MutexGuard<'a, OwnedReleaseRepository>,
    /// 技能仓储：技能提案发布时要用。
    skills: std::sync::MutexGuard<'a, OwnedSkillRepository>,
    /// 工具注册表：技能的权限从这儿来。
    tools: std::sync::MutexGuard<'a, OwnedToolRepository>,
}

fn lock(state: &AppState) -> Result<Repos<'_>, String> {
    let conversations = state
        .conversations
        .lock()
        .map_err(|_| "会话仓储不可用".to_string())?;
    let persona = state
        .persona
        .lock()
        .map_err(|_| "人格仓储不可用".to_string())?;
    let tasks = state.tasks.lock().map_err(|_| "任务仓储不可用".to_string())?;
    let skills = state
        .skills
        .lock()
        .map_err(|_| "技能仓储不可用".to_string())?;
    let tools = state
        .tools
        .lock()
        .map_err(|_| "工具仓储不可用".to_string())?;
    let artifacts = state
        .artifacts
        .lock()
        .map_err(|_| "产物仓储不可用".to_string())?;
    let feedback = state
        .feedback
        .lock()
        .map_err(|_| "反馈仓储不可用".to_string())?;
    let proposals = state
        .proposals
        .lock()
        .map_err(|_| "提案仓储不可用".to_string())?;
    let evaluations = state
        .evaluations
        .lock()
        .map_err(|_| "评测仓储不可用".to_string())?;
    let audits = state
        .audits
        .lock()
        .map_err(|_| "审计仓储不可用".to_string())?;
    let releases = state
        .releases
        .lock()
        .map_err(|_| "发布仓储不可用".to_string())?;

    Ok(Repos {
        tools,
        skills,
        conversations,
        artifacts,
        persona,
        tasks,
        feedback,
        proposals,
        evaluations,
        audits,
        releases,
    })
}

/// 把治理错误翻成界面能显示的话。
fn to_string(error: impl std::fmt::Display) -> String {
    error.to_string()
}
