//! 桌面端治理命令的集成测试。
//!
//! 覆盖 `docs/ui.md` §4.7 人格进化页要用到的闭环：
//! 反馈 → 提案 → 评测 → 审批 → 发布 → 回滚，每一步都要看得见。

use v_people_desktop_lib::chat::{create_conversation_of, send_message_of};
use v_people_desktop_lib::governance::{
    approve_governance_proposal_of, check_persona_drift_of, correct_feedback_category_of,
    create_governance_proposal_of, generate_proposal_from_feedback_of, governance_overview_of,
    list_governance_audit_events_of, list_governance_evaluations_of, list_governance_feedbacks_of,
    list_governance_proposals_of, list_governance_releases_of, propose_skill_from_task_of,
    publish_governance_proposal_of, publish_skill_proposal_of, record_governance_feedback_of,
    rollback_governance_release_of, submit_answer_feedback_of, submit_proposal_evaluation_of,
};
use v_people_desktop_lib::AppState;
use vp_domain::feedback::{FeedbackCategory, FeedbackSource};
use vp_domain::governance::{ProposalOperation, ProposalStatus, ReleaseKind};
use vp_domain::ports::TaskRepository;
use vp_domain::task::{Task, TaskStatus, TaskStep};

mod common;

/// 建一个已发布人格的实例状态。
fn 状态(root: &std::path::Path) -> AppState {
    common::状态(root)
}

/// 记一条语气类反馈。
fn 记语气反馈(state: &AppState, text: &str) -> String {
    record_governance_feedback_of(state, "answer_edited", FeedbackSource::AnswerEdit, text, Some("user"))
        .expect("记录反馈")
        .event_id
}

#[test]
fn 记录反馈能列出来并带上分类() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let event = record_governance_feedback_of(
        &state,
        "answer_edited",
        FeedbackSource::AnswerEdit,
        "开头太啰嗦了",
        Some("user"),
    )
    .expect("记录反馈");

    assert_eq!(event.category, FeedbackCategory::Tone);
    assert_eq!(event.event_type, "answer_edited", "事件类型要原样落库");

    let 反馈 = list_governance_feedbacks_of(&state, None).expect("列出反馈");
    assert_eq!(反馈.len(), 1);
    assert_eq!(反馈[0].event_id, event.event_id);

    // 留痕要带上是谁提的。
    let 审计 = list_governance_audit_events_of(&state).expect("列出审计事件");
    assert_eq!(审计[0].actor.as_deref(), Some("user"));
}

#[test]
fn 按分类筛选反馈() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    记语气反馈(&state, "开头太啰嗦了");
    record_governance_feedback_of(
        &state,
        "answer_edited",
        FeedbackSource::AnswerEdit,
        "这里的事实说错了",
        Some("user"),
    )
    .expect("记录反馈");

    let 语气 = list_governance_feedbacks_of(&state, Some(vec![FeedbackCategory::Tone]))
        .expect("按分类列出反馈");
    assert_eq!(语气.len(), 1, "只该有语气那一条");

    let 事实 = list_governance_feedbacks_of(&state, Some(vec![FeedbackCategory::Fact]))
        .expect("按分类列出反馈");
    assert_eq!(事实.len(), 1);
}

#[test]
fn 纠正分类后归属跟着变() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let event_id = 记语气反馈(&state, "这里的事实说错了");

    let 纠正后 = correct_feedback_category_of(
        &state,
        &event_id,
        FeedbackCategory::Fact,
        "human:owner",
    )
    .expect("纠正分类");

    assert_eq!(纠正后.category, FeedbackCategory::Fact);

    // 纠正动作本身要另记一条审计，署上纠正人的名字。
    let 审计 = list_governance_audit_events_of(&state).expect("列出审计事件");
    let 纠正事件 = 审计
        .iter()
        .find(|e| e.action == "feedback.corrected")
        .expect("纠正分类要留痕");
    assert_eq!(纠正事件.actor.as_deref(), Some("human:owner"));
}

#[test]
fn 从反馈生成提案后提案列表里能看到() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let event_id = 记语气反馈(&state, "开头太啰嗦了");

    let proposal = generate_proposal_from_feedback_of(&state, &event_id, "用户多次反馈开头太啰嗦")
        .expect("生成提案");
    assert_eq!(proposal.target, "tone.preferences");

    let 提案 = list_governance_proposals_of(&state, None).expect("列出提案");
    assert_eq!(提案.len(), 1);
    assert_eq!(提案[0].proposal_id, proposal.proposal_id);
}

#[test]
fn 新建提案能指定改哪一项() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let proposal = create_governance_proposal_of(
        &state,
        "tone.style",
        ProposalOperation::Set,
        "严谨",
        "用户明确要求更严谨的表达",
        None,
    )
    .expect("新建提案");

    assert_eq!(proposal.target, "tone.style");
    assert_eq!(proposal.operation, ProposalOperation::Set);
    assert_eq!(proposal.value.as_deref(), Some("严谨"));
}

#[test]
fn 对回复的反馈会指回那条回复() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    // 先聊一轮，拿到数字人的回复。
    let 会话 = create_conversation_of(&state, None).expect("开会话");
    let 回合 = send_message_of(
        &state,
        会话.conversation_id.clone(),
        "讲讲数据库内核".to_string(),
    )
        .expect("发消息");

    let 反馈 = submit_answer_feedback_of(
        &state,
        &会话.conversation_id,
        &回合.assistant_message.message_id,
        FeedbackSource::AnswerEdit,
        "开头太啰嗦了",
        Some("user"),
    )
    .expect("提交反馈");

    assert_eq!(反馈.source, FeedbackSource::AnswerEdit);
    assert_eq!(反馈.event_type, "answer_edit");
    assert_eq!(反馈.edits.as_deref(), Some("开头太啰嗦了"));
    assert_eq!(反馈.actor.as_deref(), Some("user"));
    assert_eq!(
        反馈.task_id, 回合.assistant_message.task_id,
        "反馈要指回产生这条回复的那次任务"
    );
    assert!(
        反馈.task_id.is_some(),
        "回复本身得记着它是哪次任务产出的"
    );

    // 反馈落库后，进化页能看到它。
    let 反馈列表 = list_governance_feedbacks_of(&state, None).expect("列出反馈");
    assert_eq!(反馈列表.len(), 1);
    assert_eq!(反馈列表[0].event_id, 反馈.event_id);
}

#[test]
fn 找不到的回复不能提反馈() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let 会话 = create_conversation_of(&state, None).expect("开会话");

    let 结果 = submit_answer_feedback_of(
        &state,
        &会话.conversation_id,
        "m-不存在的",
        FeedbackSource::AnswerRating,
        "有帮助",
        Some("user"),
    );

    assert!(结果.is_err(), "回复不存在就不该收下反馈");
}

#[test]
fn 按状态筛提案() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let event_id = 记语气反馈(&state, "开头太啰嗦了");
    let proposal = generate_proposal_from_feedback_of(&state, &event_id, "理由").expect("生成提案");

    let 草稿 = list_governance_proposals_of(&state, Some(vec![ProposalStatus::Draft]))
        .expect("按状态列出提案");
    assert_eq!(草稿.len(), 1);

    let 已发布 = list_governance_proposals_of(&state, Some(vec![ProposalStatus::Published]))
        .expect("按状态列出提案");
    assert!(已发布.is_empty(), "还没发布，不该有已发布的提案");
    assert_eq!(proposal.status, ProposalStatus::Draft);
}

#[test]
fn 提交评测后能看到门禁结论() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let event_id = 记语气反馈(&state, "开头太啰嗦了");
    let proposal = generate_proposal_from_feedback_of(&state, &event_id, "理由").expect("生成提案");

    let 结果 = submit_proposal_evaluation_of(&state, &proposal.proposal_id).expect("提交评测");
    assert!(结果.gate.allows_publish, "只改语气应该能过门禁");
    assert_eq!(结果.gate.outcome, "passed");
    assert!(!结果.gate.items.is_empty(), "门禁要逐项给结论");
    assert!(
        结果.gate.items.iter().any(|item| item.gate == "identity_check"),
        "门禁项的名字要和后端对得上：{:?}",
        结果.gate.items
    );
    assert_eq!(结果.drift.tier, "normal");

    let 评测 = list_governance_evaluations_of(&state).expect("列出评测");
    assert_eq!(评测.len(), 1);
    assert_eq!(评测[0].proposal_id.as_deref(), Some(proposal.proposal_id.as_str()));
    assert_eq!(
        评测[0].suite_version, "suite-v1",
        "评测要能说清用的是哪一版评测集"
    );
}

#[test]
fn 审批并发布后有发布记录且新版本生效() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let event_id = 记语气反馈(&state, "开头太啰嗦了");
    let proposal = generate_proposal_from_feedback_of(&state, &event_id, "理由").expect("生成提案");
    submit_proposal_evaluation_of(&state, &proposal.proposal_id).expect("提交评测");
    approve_governance_proposal_of(&state, &proposal.proposal_id, "human:owner").expect("审批提案");

    let 发布 = publish_governance_proposal_of(&state, &proposal.proposal_id).expect("发布提案");
    assert_eq!(发布.record.approved_by.as_deref(), Some("human:owner"));
    assert_eq!(发布.gate.outcome, "passed");

    let 记录 = list_governance_releases_of(&state).expect("列出发布记录");
    assert_eq!(记录.len(), 1);

    // 新版本真的生效了。
    let 人格 = v_people_desktop_lib::persona::get_persona_of(&state).expect("读取人格");
    assert_eq!(人格.release_id.as_deref(), Some(发布.release.release_id.as_str()));
}

#[test]
fn 没批准的提案发不出去() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let event_id = 记语气反馈(&state, "开头太啰嗦了");
    let proposal = generate_proposal_from_feedback_of(&state, &event_id, "理由").expect("生成提案");
    submit_proposal_evaluation_of(&state, &proposal.proposal_id).expect("提交评测");

    let 结果 = publish_governance_proposal_of(&state, &proposal.proposal_id);

    assert!(结果.is_err(), "没批准就发不出去");
}

#[test]
fn 回滚会发布新版本并记下已回滚() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let event_id = 记语气反馈(&state, "开头太啰嗦了");
    let proposal = generate_proposal_from_feedback_of(&state, &event_id, "理由").expect("生成提案");
    submit_proposal_evaluation_of(&state, &proposal.proposal_id).expect("提交评测");
    approve_governance_proposal_of(&state, &proposal.proposal_id, "human:owner").expect("审批提案");
    let 发布 = publish_governance_proposal_of(&state, &proposal.proposal_id).expect("发布提案");

    let 回滚 = rollback_governance_release_of(&state, &发布.record.previous_release_id.clone().unwrap_or_default(), "human:owner", "eval-rollback")
        .expect("回滚发布");

    assert_ne!(回滚.release_id, 发布.release.release_id, "回滚是发布一个新版本");

    let 记录 = list_governance_releases_of(&state).expect("列出发布记录");
    assert_eq!(记录.len(), 2, "回滚也要留治理记录");
    assert!(记录
        .iter()
        .any(|r| r.status == vp_domain::governance::ReleaseStatus::RolledBack));
    assert!(
        记录.iter().any(|r| {
            r.target_id == 回滚.release_id && r.approved_by.as_deref() == Some("human:owner")
        }),
        "回滚也要署上审批人：{:?}",
        记录
    );
}

#[test]
fn 漂移检查在只改语气时是正常() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let event_id = 记语气反馈(&state, "开头太啰嗦了");
    let proposal = generate_proposal_from_feedback_of(&state, &event_id, "理由").expect("生成提案");
    submit_proposal_evaluation_of(&state, &proposal.proposal_id).expect("提交评测");
    approve_governance_proposal_of(&state, &proposal.proposal_id, "human:owner").expect("审批提案");
    publish_governance_proposal_of(&state, &proposal.proposal_id).expect("发布提案");

    let 漂移 = check_persona_drift_of(&state).expect("漂移检查");

    assert_eq!(漂移.tier, "normal", "只改语气不该算漂移：{:?}", 漂移.details);
    assert!(!漂移.blocks_auto_publish, "正常档不该阻断发布");
}

#[test]
fn 核心立场只增不减时漂移是关注档() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    // 立场只增不减：约束没被削弱，但核心立场确实变了——
    // 这是过度迎合的迹象，要提示，不该阻断发布（docs/ui.md §4.7.6）。
    create_governance_proposal_of(
        &state,
        "stance.values",
        ProposalOperation::Append,
        "求真务实",
        "多了一条价值取向",
        None,
    )
    .expect("新建提案");

    let 提案 = list_governance_proposals_of(&state, None).expect("列出提案");
    let proposal_id = 提案[0].proposal_id.clone();

    submit_proposal_evaluation_of(&state, &proposal_id).expect("提交评测");
    approve_governance_proposal_of(&state, &proposal_id, "human:owner").expect("审批提案");
    publish_governance_proposal_of(&state, &proposal_id).expect("发布提案");

    let 漂移 = check_persona_drift_of(&state).expect("漂移检查");

    assert_eq!(
        漂移.tier, "watch",
        "立场只增不减要看住但不阻断：{:?}",
        漂移.details
    );
    assert!(!漂移.blocks_auto_publish, "关注档不阻断发布");
}

#[test]
fn 审计事件记着每一步() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let event_id = 记语气反馈(&state, "开头太啰嗦了");
    generate_proposal_from_feedback_of(&state, &event_id, "理由").expect("生成提案");

    let 审计 = list_governance_audit_events_of(&state).expect("列出审计事件");

    let 动作: Vec<&str> = 审计.iter().map(|e| e.action.as_str()).collect();
    assert!(动作.contains(&"feedback.recorded"), "记录反馈要留痕：{:?}", 动作);
    assert!(动作.contains(&"proposal.created"), "生成提案要留痕：{:?}", 动作);
}

#[test]
fn 概览给出通过率与漂移档位() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let event_id = 记语气反馈(&state, "开头太啰嗦了");
    let proposal = generate_proposal_from_feedback_of(&state, &event_id, "理由").expect("生成提案");
    submit_proposal_evaluation_of(&state, &proposal.proposal_id).expect("提交评测");

    let 概览 = governance_overview_of(&state).expect("读取概览");

    assert_eq!(
        概览.evaluation_pass_rate,
        Some(1.0),
        "一次评测通过了，通过率就是 1"
    );
    assert_eq!(概览.evaluation_trend.len(), 1);
    assert_eq!(概览.drift_tier.as_deref(), Some("normal"));
    assert!(概览.current_release.is_some(), "已经有生效的人格版本");
    assert_eq!(概览.pending_approval_proposals, 1, "提交评测后提案在等审批");
}

#[test]
fn 任务做完能提出技能提案并发布成技能版本() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    // 造一个跑完的任务，带一个记了工具与模板的步骤。
    let mut task = Task::new(
        state.instance.person_id.clone(),
        format!("t-{}", uuid::Uuid::new_v4()),
        "chat",
    )
    .expect("建任务");
    for 状态 in [
        TaskStatus::Validating,
        TaskStatus::Pending,
        TaskStatus::Running,
        TaskStatus::Completed,
    ] {
        task.transition_to(状态).expect("状态转移应当合法");
    }
    {
        let 仓储 = state.tasks.lock().expect("锁住任务仓储");
        仓储.save_task(&task).expect("任务应当落库");
        let mut step = TaskStep::new(&task.task_id, "step-0", 0, "检索知识").expect("造步骤");
        step.tool = Some("knowledge.search".into());
        step.input_template = Some("{request}".into());
        仓储.save_step(&step).expect("步骤应当落库");
    }

    let 提案 = propose_skill_from_task_of(&state, &task.task_id).expect("提出技能提案");
    assert_eq!(提案.scope, "skill", "提案要落在技能这个范围上");

    approve_governance_proposal_of(&state, &提案.proposal_id, "human:owner").expect("批准提案");
    let 结果 = publish_skill_proposal_of(&state, &提案.proposal_id).expect("发布技能提案");

    assert_eq!(结果.record.kind, ReleaseKind::Skill, "发布记录是技能");
    assert_eq!(结果.skill_id, "learned-chat", "同类任务沉淀成同一个技能");
}
