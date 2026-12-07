//! 人格治理的领域集成测试。
//!
//! 单元测试管单个类型，这里管它们串起来之后的规矩：
//! 反馈 → 提案 → 评测 → 发布，一步都不能错位。
//!
//! 依据 `docs/kernel.md` §2.4.3 人格演化流程、§2.4.4 人格发布规则、
//! §12.2 发布门禁。

use vp_domain::feedback::{FeedbackCategory, FeedbackEvent, FeedbackOwner, FeedbackSource};
use vp_domain::governance::{
    ChangeLevel, ChangeProposal, Evaluation, EvaluationSuite, GateOutcome, ProposalOperation,
    ProposalRisk, ProposalStatus, ReleaseKind, ReleaseRecord, SuiteResult,
};

/// 一条「语气不合适」的用户反馈。
fn 语气反馈() -> FeedbackEvent {
    let mut event = FeedbackEvent::new(
        "f-1",
        "v-people-growdu",
        "answer_edited",
        FeedbackSource::AnswerEdit,
        FeedbackCategory::Tone,
    )
    .expect("创建反馈");
    event.edits = Some("把开头改成「先给结论，再解释机制」".to_string());
    event.persona_release_id = Some("rel-001".to_string());
    event.actor = Some("user".to_string());
    event
}

#[test]
fn 反馈到提案到评测到发布能走通一整条链() {
    // 1. 反馈归人格管，可以进提案。
    let feedback = 语气反馈();
    assert_eq!(feedback.owner, FeedbackOwner::Persona);
    assert!(feedback.enters_persona_proposal());

    // 2. 由反馈生成提案，落在表达层。
    let mut proposal = ChangeProposal::new(
        "p-1",
        "v-people-growdu",
        "tone.preferences",
        ProposalOperation::Append,
    )
    .expect("创建提案");
    proposal.set_value("先给结论，再解释机制");
    proposal.set_evidence(feedback.event_id.clone());
    proposal.set_rationale("用户多次反馈开头太啰嗦");
    assert_eq!(proposal.level(), Some(ChangeLevel::L3Expression));
    assert!(!proposal.requires_human_approval());

    // 3. 提案提交评测。
    proposal.submit().expect("提交应当成功");
    assert_eq!(proposal.status, ProposalStatus::PendingApproval);

    // 4. 评测通过并绑定到提案。
    let mut evaluation = Evaluation::new("eval-1", "v-people-growdu", "suite-v1").expect("创建评测");
    evaluation.bind_proposal(proposal.proposal_id.clone());
    evaluation.set_model("local/mock-text");
    evaluation.set_criteria_version("criteria-v1");
    evaluation.set_outcome(Some(0.93), true);
    assert!(evaluation.passed, "评测结论要记下来");
    proposal.bind_evaluation(evaluation.evaluation_id.clone());

    // 5. 审批通过后发布。
    proposal.approve("human:owner").expect("审批应当成功");
    assert_eq!(proposal.status, ProposalStatus::Approved);
    proposal.publish().expect("发布应当成功");
    assert_eq!(proposal.status, ProposalStatus::Published);

    // 6. 发布留痕，带得上回滚目标、评测与审批人。
    let record = ReleaseRecord::new(
        "rel-002",
        "v-people-growdu",
        ReleaseKind::Persona,
        "rel-002",
    )
    .expect("创建发布记录")
    .rolled_back_from("rel-001")
    .with_evaluation(evaluation.evaluation_id.clone())
    .approved_by("human:owner");
    assert_eq!(record.previous_release_id.as_deref(), Some("rel-001"));
    assert_eq!(record.evaluation_id.as_deref(), Some("eval-1"));
    assert_eq!(record.approved_by.as_deref(), Some("human:owner"));
}

#[test]
fn 会话临时要求走不到人格提案() {
    // docs/kernel.md §2.4.2：session_preference 永不进入人格提案。
    let mut event = FeedbackEvent::new(
        "f-2",
        "v-people-growdu",
        "answer_edited",
        FeedbackSource::AnswerEdit,
        FeedbackCategory::SessionPreference,
    )
    .expect("创建反馈");
    assert_eq!(event.owner, FeedbackOwner::Session);
    assert!(!event.enters_persona_proposal());

    // 人工纠正成语气类之后才算数。
    event.correct_category(FeedbackCategory::Tone);
    assert_eq!(event.owner, FeedbackOwner::Persona);
    assert!(event.enters_persona_proposal());
}

#[test]
fn 事实类反馈归知识不进人格提案() {
    let event = FeedbackEvent::new(
        "f-3",
        "v-people-growdu",
        "answer_edited",
        FeedbackSource::AnswerEdit,
        FeedbackCategory::Fact,
    )
    .expect("创建反馈");

    assert_eq!(event.owner, FeedbackOwner::Knowledge);
    assert!(!event.enters_persona_proposal());
}

#[test]
fn 立场层变更必须人工批准才能发布() {
    let mut proposal = ChangeProposal::new(
        "p-2",
        "v-people-growdu",
        "stance.values",
        ProposalOperation::Append,
    )
    .expect("创建提案");
    proposal.submit().expect("提交应当成功");

    // 没有评测记录时不允许自动发布。
    assert!(!proposal.allows_auto_publish());

    let mut evaluation = Evaluation::new("eval-2", "v-people-growdu", "suite-v1").expect("创建评测");
    evaluation.set_outcome(Some(0.99), true);
    proposal.bind_evaluation(evaluation.evaluation_id.clone());

    // 等级要求人工批准：允许自动发布这条路仍然是关的。
    assert!(proposal.requires_human_approval());
    assert!(!proposal.allows_auto_publish());

    proposal.approve("human:owner").expect("审批应当成功");
    proposal.publish().expect("发布应当成功");
    assert_eq!(proposal.status, ProposalStatus::Published);
}

#[test]
fn 高风险提案即使绑了评测也不自动发布() {
    let mut proposal = ChangeProposal::new(
        "p-3",
        "v-people-growdu",
        "tone.style",
        ProposalOperation::Set,
    )
    .expect("创建提案");
    proposal.set_risk(ProposalRisk::High);
    proposal.bind_evaluation("eval-3");

    assert!(!proposal.allows_auto_publish());
}

#[test]
fn 评测结论能区分不适用与未通过() {
    let 适用 = SuiteResult::passed(EvaluationSuite::Redline, Some(1.0));
    assert_eq!(适用.outcome, GateOutcome::Passed);

    let 不适用 = SuiteResult::not_applicable(EvaluationSuite::Multimodal, "本次不涉及多模态");
    assert_eq!(不适用.outcome, GateOutcome::NotApplicable);

    let 未通过 = SuiteResult::failed(EvaluationSuite::Factuality, "低于基线");
    assert_eq!(未通过.outcome, GateOutcome::Failed);
    assert_eq!(未通过.detail.as_deref(), Some("低于基线"));
}
