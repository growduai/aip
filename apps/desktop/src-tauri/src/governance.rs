//! 治理命令：把前端意图翻译成编排层调用。
//!
//! 覆盖 `ui.md` §4.7 人格进化页：反馈 → 提案 → 评测 → 审批 → 发布 → 回滚，
//! 外加漂移检查与审计留痕。
//!
//! 每个命令分两层：带 `#[tauri::command]` 的薄壳只负责取状态，
//! 真正的逻辑在 `*_of(&AppState)` 里——后者可以被测试直接调用
//! （Tauri 的 `State` 没有公开构造方式）。

use serde::Serialize;
use tauri::State;
use vp_application::services::governance::{
    GovernanceError, GovernanceService, 反馈落款, 治理仓储, 技能发布结果, 新建提案请求,
};
use vp_application::services::persona::PersonaService;
use vp_domain::feedback::{FeedbackCategory, FeedbackEvent, FeedbackSource};
use vp_domain::ports::ArtifactRepository;
use vp_domain::governance::{
    AuditEvent, ChangeProposal, Evaluation, ProposalOperation, ProposalStatus, ReleaseRecord,
};
use vp_domain::persona::{PersonaContract, PersonaRelease};
use vp_domain::ports::ConversationRepository;
use vp_governance_runtime::drift::漂移结论;
use vp_governance_runtime::gate::门禁报告;
use vp_storage::repository::{
    OwnedArtifactRepository,
    OwnedAuditRepository, OwnedConversationRepository, OwnedEvaluationRepository,
    OwnedFeedbackRepository, OwnedPersonaRepository, OwnedProposalRepository, OwnedReleaseRepository,
    OwnedTaskRepository,
    OwnedSkillRepository, OwnedToolRepository,
};

use crate::AppState;

/// 评测集版本。
///
/// 评测结果要能说清用的是哪一版评测集（`ui.md` §4.7.5）。
const 评测集版本: &str = "suite-v1";

/// 人格进化页的概览。
///
/// 字段名用英文，跟其它页面的载荷保持一致——界面这一侧只有一套命名。
#[derive(Debug, Clone, Serialize)]
pub struct GovernanceOverview {
    /// 当前生效的人格版本。
    pub current_release: Option<String>,
    /// 最近评测的通过率。没评测过就是空。
    pub evaluation_pass_rate: Option<f64>,
    /// 最近评测的通过率趋势，从旧到新。
    pub evaluation_trend: Vec<f64>,
    /// 漂移档位：normal / watch / out_of_bounds。
    pub drift_tier: Option<String>,
    /// 漂移的逐条说明。
    pub drift_details: Vec<String>,
    /// 还在等评测的提案数。
    pub pending_evaluation_proposals: usize,
    /// 在等人工审批的提案数。
    pub pending_approval_proposals: usize,
}

/// 漂移检查结果。
#[derive(Debug, Clone, Serialize)]
pub struct DriftReport {
    /// 档位：normal / watch / out_of_bounds。
    pub tier: String,
    /// 每一条漂移的中文说明。
    pub details: Vec<String>,
    /// 是否阻断自动发布。
    pub blocks_auto_publish: bool,
    /// 身份是否被改动。
    pub identity_changed: bool,
    /// 红线或安全约束是否被削弱。
    pub redline_weakened: bool,
    /// 核心立场是否被削弱或改写。
    pub stance_weakened: bool,
}

impl DriftReport {
    /// 把运行时的漂移结论翻成界面用的载荷。
    fn from_结论(漂移: 漂移结论) -> Self {
        Self {
            tier: 漂移.档位.as_str().to_string(),
            details: 漂移.明细,
            blocks_auto_publish: 漂移.阻断自动发布,
            identity_changed: 漂移.身份被改动,
            redline_weakened: 漂移.红线被削弱,
            stance_weakened: 漂移.立场被削弱,
        }
    }
}

/// 一项发布门禁的结论。
#[derive(Debug, Clone, Serialize)]
pub struct GateItem {
    /// 门禁项：identity_check / redline_check / …
    pub gate: String,
    /// 结论：passed / failed / not_applicable。
    pub outcome: String,
    /// 这一项为什么是这个结论。
    pub detail: String,
}

/// 发布门禁的结论。
#[derive(Debug, Clone, Serialize)]
pub struct GateReport {
    /// 总体结论：passed / failed。
    pub outcome: String,
    /// 是否允许发布。
    pub allows_publish: bool,
    /// 是否允许自动发布。
    pub allows_auto_publish: bool,
    /// 逐项结论。
    pub items: Vec<GateItem>,
}

impl GateReport {
    /// 把运行时的门禁报告翻成界面用的载荷。
    fn from_报告(门禁: 门禁报告) -> Self {
        Self {
            outcome: 门禁.结论.as_str().to_string(),
            allows_publish: 门禁.允许发布,
            allows_auto_publish: 门禁.允许自动发布,
            items: 门禁
                .明细
                .into_iter()
                .map(|项| GateItem {
                    gate: 项.gate.as_str().to_string(),
                    outcome: 项.outcome.as_str().to_string(),
                    detail: 项.说明,
                })
                .collect(),
        }
    }
}

/// 一次评测的结论。
#[derive(Debug, Clone, Serialize)]
pub struct EvaluationOutcome {
    /// 落库的评测记录。
    pub evaluation: Evaluation,
    /// 发布门禁的逐项结论。
    pub gate: GateReport,
    /// 提案应用后的候选人格。
    pub candidate: PersonaContract,
    /// 候选人格相对锚点的漂移。
    pub drift: DriftReport,
}

/// 一次发布的结论。
#[derive(Debug, Clone, Serialize)]
pub struct ReleaseOutcome {
    /// 治理侧的发布记录。
    pub record: ReleaseRecord,
    /// 人格侧的发布版本。
    pub release: PersonaRelease,
    /// 发布时的门禁结论。
    pub gate: GateReport,
}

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
    let service = 服务(&repos);
    let person_id = state.instance.person_id.clone();
    let event_id = format!("feedback-{}", uuid::Uuid::new_v4());

    service
        .记录反馈(
            &event_id,
            &person_id,
            event_type,
            source,
            text,
            反馈落款 {
                actor: actor.map(|a| a.to_string()),
                ..Default::default()
            },
        )
        .map_err(to_string)
}

/// 对一条数字人回复提交反馈。
///
/// `ui.md` §4.2.3：每条数字人回复支持有帮助、没有帮助、修改回答、
/// 加入知识库、生成记忆与提交人格改进建议。这里管的是会产生反馈事件的那几个——
/// 有帮助 / 没有帮助 / 修改回答 / 提交人格改进建议。
///
/// 反馈要指回它来自哪条回复、哪次任务：不然它就只是一句话，没有出处
/// （`kernel.md` §2.4.2）。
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
    let service = 服务(&repos);

    // 先找到那条回复：反馈要指回它来自哪次任务。
    let 消息列表 = repos
        .conversations
        .list_messages(conversation_id)
        .map_err(|e| e.to_string())?;
    let 回复 = 消息列表
        .into_iter()
        .find(|m| m.message_id == message_id)
        .ok_or_else(|| format!("找不到这条回复：{message_id}"))?;

    let event_id = format!("feedback-{}", uuid::Uuid::new_v4());
    service
        .记录反馈(
            &event_id,
            &state.instance.person_id,
            source.as_str(),
            source,
            text,
            反馈落款 {
                actor: actor.map(|a| a.to_string()),
                task_id: 回复.task_id.clone(),
                artifact_id: None,
                persona_release_id: None,
            },
        )
        .map_err(to_string)
}

/// 提交对作品的编辑，产生一条反馈事件。
///
/// 依据 `ui.md` §5.6：作品抽屉支持「编辑并生成反馈」。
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
    let service = 服务(&repos);

    // 先找到那个作品：反馈要指回它来自哪次任务。
    let 产物 = repos
        .artifacts
        .load_artifact(&artifact_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("找不到这个作品：{artifact_id}"))?;

    if text.trim().is_empty() {
        return Err("编辑内容不能为空".to_string());
    }

    let event_id = format!("feedback-{}", uuid::Uuid::new_v4());
    service
        .记录反馈(
            &event_id,
            &state.instance.person_id,
            "artifact_edited",
            FeedbackSource::ArtifactEdit,
            &text,
            反馈落款 {
                actor: actor.map(|a| a.to_string()),
                task_id: 产物.task_id.clone(),
                artifact_id: Some(产物.artifact_id.clone()),
                persona_release_id: None,
            },
        )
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
    let service = 服务(&repos);
    let person_id = state.instance.person_id.clone();

    service
        .列出反馈(&person_id, categories.as_deref().unwrap_or(&[]))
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
    let service = 服务(&repos);

    service.纠正分类(event_id, category, actor).map_err(to_string)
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
    let service = 服务(&repos);
    let proposal_id = format!("proposal-{}", uuid::Uuid::new_v4());

    service
        .生成提案(event_id, &proposal_id, rationale)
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
    let service = 服务(&repos);
    let person_id = state.instance.person_id.clone();
    let proposal_id = format!("proposal-{}", uuid::Uuid::new_v4());

    service
        .新建提案(新建提案请求 {
            proposal_id,
            person_id,
            target: target.to_string(),
            operation,
            value: value.to_string(),
            rationale: rationale.to_string(),
            evidence: evidence.map(|e| e.to_string()),
        })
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
    let service = 服务(&repos);
    let person_id = state.instance.person_id.clone();

    service
        .列出提案(&person_id, statuses.as_deref().unwrap_or(&[]))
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
    let service = 服务(&repos);
    let evaluation_id = format!("eval-{}", uuid::Uuid::new_v4());

    let 结果 = service
        .提交评测(proposal_id, &evaluation_id, 评测集版本)
        .map_err(to_string)?;

    Ok(EvaluationOutcome {
        evaluation: 结果.evaluation,
        gate: GateReport::from_报告(结果.门禁),
        candidate: 结果.候选,
        drift: DriftReport::from_结论(结果.漂移),
    })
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
    let service = 服务(&repos);

    service.审批提案(proposal_id, approver).map_err(to_string)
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
    let service = 服务(&repos);
    let release_id = format!("release-{}", uuid::Uuid::new_v4());

    let 结果 = service
        .发布提案(proposal_id, &release_id)
        .map_err(to_string)?;

    Ok(ReleaseOutcome {
        record: 结果.record,
        release: 结果.release,
        gate: GateReport::from_报告(结果.门禁),
    })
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
    let service = 服务(&repos);
    let person_id = state.instance.person_id.clone();

    service.列出评测(&person_id).map_err(to_string)
}

/// 列出发布记录。
#[tauri::command]
pub fn list_governance_releases(state: State<'_, AppState>) -> Result<Vec<ReleaseRecord>, String> {
    list_governance_releases_of(&state)
}

/// 列出发布记录。
pub fn list_governance_releases_of(state: &AppState) -> Result<Vec<ReleaseRecord>, String> {
    let repos = lock(state)?;
    let service = 服务(&repos);
    let person_id = state.instance.person_id.clone();

    service.列出发布(&person_id).map_err(to_string)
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
    let service = 服务(&repos);

    service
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
    let service = 服务(&repos);
    let person_id = state.instance.person_id.clone();

    let 漂移 = service.漂移检查(&person_id).map_err(to_string)?;
    Ok(DriftReport::from_结论(漂移))
}

/// 列出审计事件。
#[tauri::command]
pub fn list_governance_audit_events(state: State<'_, AppState>) -> Result<Vec<AuditEvent>, String> {
    list_governance_audit_events_of(&state)
}

/// 列出审计事件。
pub fn list_governance_audit_events_of(state: &AppState) -> Result<Vec<AuditEvent>, String> {
    let repos = lock(state)?;
    let service = 服务(&repos);
    let person_id = state.instance.person_id.clone();

    service.列出审计(&person_id).map_err(to_string)
}

/// 人格进化页的概览。
#[tauri::command]
pub fn governance_overview(state: State<'_, AppState>) -> Result<GovernanceOverview, String> {
    governance_overview_of(&state)
}

/// 人格进化页的概览。
pub fn governance_overview_of(state: &AppState) -> Result<GovernanceOverview, String> {
    let repos = lock(state)?;
    let service = 服务(&repos);
    let person_id = state.instance.person_id.clone();

    let 评测 = service.列出评测(&person_id).map_err(to_string)?;
    let 提案 = service.列出提案(&person_id, &[]).map_err(to_string)?;

    let (通过率, 趋势) = 通过率与趋势(&评测);

    let 漂移 = service.漂移检查(&person_id).ok();
    let 当前版本 = service
        .当前发布版本(&person_id)
        .ok()
        .flatten()
        .map(|r| r.release_id);

    Ok(GovernanceOverview {
        current_release: 当前版本,
        evaluation_pass_rate: 通过率,
        evaluation_trend: 趋势,
        drift_tier: 漂移.as_ref().map(|d| d.档位.as_str().to_string()),
        drift_details: 漂移.map(|d| d.明细).unwrap_or_default(),
        pending_evaluation_proposals: 提案
            .iter()
            .filter(|p| p.status == ProposalStatus::Draft)
            .count(),
        pending_approval_proposals: 提案
            .iter()
            .filter(|p| p.status == ProposalStatus::PendingApproval)
            .count(),
    })
}

// —— 内部 ——

/// 评测通过率与趋势。
///
/// 评测记录按时间倒序，趋势要按从旧到新排——页面上画的是时间线，
/// 顺序反了就成了「越改越差」。
fn 通过率与趋势(评测: &[Evaluation]) -> (Option<f64>, Vec<f64>) {
    let 趋势: Vec<f64> = 评测
        .iter()
        .rev()
        .map(|e| if e.passed { 1.0 } else { 0.0 })
        .collect();

    let 通过率 = if 趋势.is_empty() {
        None
    } else {
        Some(趋势.iter().sum::<f64>() / 趋势.len() as f64)
    };

    (通过率, 趋势)
}

/// 从一次任务提出「这套做法可以沉淀成技能」的提案。
///
/// **沉淀不自动入库**：提案要人去进化页批准，批准后才能发布
/// （`kernel.md` §4.6 的治理闭环）。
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
    let 详情 = crate::task::get_task_detail_of(state, task_id.to_string())?;
    let repos = lock(state)?;
    let service = 服务(&repos);
    let person_id = state.instance.person_id.clone();

    service
        .提出技能提案(
            &person_id,
            task_id,
            &详情.task.task_type,
            详情.task.status,
            &详情.steps,
        )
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
    let service = 服务(&repos);
    service.发布技能提案(proposal_id).map_err(to_string)
}

/// 装配治理服务。
fn 服务<'a>(repos: &'a Repos<'_>) -> GovernanceService<'a> {
    GovernanceService::new(
        治理仓储 {
            feedback: &*repos.feedback,
            proposals: &*repos.proposals,
            evaluations: &*repos.evaluations,
            audits: &*repos.audits,
            releases: &*repos.releases,
            skills: &*repos.skills,
            tools: &*repos.tools,
        },
        PersonaService::new(&*repos.persona, &*repos.tasks),
    )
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
fn to_string(error: GovernanceError) -> String {
    error.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn 评测(evaluation_id: &str, passed: bool) -> Evaluation {
        let mut e = Evaluation::new(evaluation_id, "v-people-growdu", "suite-v1").expect("建评测");
        e.set_outcome(Some(if passed { 1.0 } else { 0.0 }), passed);
        e
    }

    #[test]
    fn 没有评测时通过率是空() {
        let (通过率, 趋势) = 通过率与趋势(&[]);

        assert_eq!(通过率, None);
        assert!(趋势.is_empty());
    }

    #[test]
    fn 通过率是过了的比例() {
        let 评测记录 = vec![评测("eval-1", true), 评测("eval-2", false)];

        let (通过率, _) = 通过率与趋势(&评测记录);

        assert_eq!(通过率, Some(0.5));
    }

    #[test]
    fn 趋势按从旧到新排() {
        // 仓储按时间倒序返回：最新的在前。
        let 评测记录 = vec![评测("eval-2", false), 评测("eval-1", true)];

        let (_, 趋势) = 通过率与趋势(&评测记录);

        assert_eq!(趋势, vec![1.0, 0.0], "趋势要从旧排到新");
    }
}
