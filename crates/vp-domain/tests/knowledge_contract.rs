//! 知识领域模型的契约测试。
//!
//! 依据 `docs/kernel.md` §2.7：知识条目有七态生命周期，核验分四层，
//! 前两层必开、后两层按需，且有三条硬约束。

use vp_domain::knowledge::{
    DeterministicChecks, KnowledgeLifecycle, LayerOutcome, SemanticOutcome, StructuralChecks,
    VerificationDecision, VerificationLayer, VerificationStatus, 语义核验结论,
};

fn 全部通过() -> (DeterministicChecks, StructuralChecks) {
    (
        DeterministicChecks {
            parsed_ok: true,
            sha256_matches: true,
            chunk_traceable: true,
            encoding_ok: true,
            non_empty: true,
        },
        StructuralChecks {
            metadata_complete: true,
            not_duplicate: true,
            classifiable: true,
            validity_fields_present: true,
        },
    )
}

#[test]
fn 生命周期恰好七态() {
    assert_eq!(KnowledgeLifecycle::all().len(), 7);
}

#[test]
fn 候选经核验进入生效() {
    assert!(KnowledgeLifecycle::Candidate.can_transition_to(KnowledgeLifecycle::Validating));
    assert!(KnowledgeLifecycle::Validating.can_transition_to(KnowledgeLifecycle::Active));
    assert!(KnowledgeLifecycle::Validating.can_transition_to(KnowledgeLifecycle::Rejected));
}

#[test]
fn 生效版本可被替代失效与归档() {
    assert!(KnowledgeLifecycle::Active.can_transition_to(KnowledgeLifecycle::Superseded));
    assert!(KnowledgeLifecycle::Active.can_transition_to(KnowledgeLifecycle::Expired));
    assert!(KnowledgeLifecycle::Active.can_transition_to(KnowledgeLifecycle::Archived));
    assert!(KnowledgeLifecycle::Superseded.can_transition_to(KnowledgeLifecycle::Archived));
    assert!(KnowledgeLifecycle::Expired.can_transition_to(KnowledgeLifecycle::Archived));
}

#[test]
fn 核验未通过是终态() {
    assert!(KnowledgeLifecycle::Rejected.is_terminal());
    assert!(!KnowledgeLifecycle::Candidate.can_transition_to(KnowledgeLifecycle::Active));
    assert!(!KnowledgeLifecycle::Candidate.can_transition_to(KnowledgeLifecycle::Rejected));
}

#[test]
fn 状态字符串与数据库枚举一致() {
    assert_eq!(KnowledgeLifecycle::Candidate.as_str(), "candidate");
    assert_eq!(KnowledgeLifecycle::Validating.as_str(), "validating");
    assert_eq!(KnowledgeLifecycle::Active.as_str(), "active");
    assert_eq!(KnowledgeLifecycle::Rejected.as_str(), "rejected");
    assert_eq!(KnowledgeLifecycle::Superseded.as_str(), "superseded");
    assert_eq!(KnowledgeLifecycle::Expired.as_str(), "expired");
    assert_eq!(KnowledgeLifecycle::Archived.as_str(), "archived");
}

#[test]
fn 核验状态四种取值() {
    assert_eq!(VerificationStatus::Unverified.as_str(), "unverified");
    assert_eq!(VerificationStatus::Passed.as_str(), "passed");
    assert_eq!(VerificationStatus::Flagged.as_str(), "flagged");
    assert_eq!(VerificationStatus::Rejected.as_str(), "rejected");
}

#[test]
fn 核验通过时自动生效() {
    let (deterministic, structural) = 全部通过();
    let outcome = vp_domain::knowledge::verify(&deterministic, &structural, 语义核验结论::未启用, false);

    assert_eq!(outcome.decision, VerificationDecision::Activate);
    assert_eq!(outcome.layers[0].layer, VerificationLayer::L0);
    assert_eq!(outcome.layers[0].outcome, LayerOutcome::Pass);
    assert_eq!(outcome.layers[1].layer, VerificationLayer::L1);
}

#[test]
fn 确定性核验不通过直接驳回() {
    let (mut deterministic, structural) = 全部通过();
    deterministic.sha256_matches = false;

    let outcome = vp_domain::knowledge::verify(&deterministic, &structural, 语义核验结论::未启用, false);

    assert_eq!(outcome.decision, VerificationDecision::Reject);
    assert_eq!(outcome.layers[0].outcome, LayerOutcome::Fail);
}

#[test]
fn 结构核验不通过退回候选补元数据() {
    let (deterministic, mut structural) = 全部通过();
    structural.metadata_complete = false;

    let outcome = vp_domain::knowledge::verify(&deterministic, &structural, 语义核验结论::未启用, false);

    assert_eq!(
        outcome.decision,
        VerificationDecision::ReturnToCandidate,
        "L1 不通过应退回 candidate，而不是驳回"
    );
}

#[test]
fn 语义核验默认关闭此时置信度为空() {
    let (deterministic, structural) = 全部通过();
    let outcome = vp_domain::knowledge::verify(&deterministic, &structural, 语义核验结论::未启用, false);

    assert_eq!(outcome.layers[2].layer, VerificationLayer::L2);
    assert_eq!(outcome.layers[2].outcome, LayerOutcome::Skipped);
    assert_eq!(
        outcome.confidence, None,
        "未做语义核验时不得给出置信度数字"
    );
}

#[test]
fn 语义核验通过才给出置信度() {
    let (deterministic, structural) = 全部通过();
    let outcome = vp_domain::knowledge::verify(
        &deterministic,
        &structural,
        语义核验结论::判定(SemanticOutcome {
            verdict: vp_domain::knowledge::SemanticVerdict::Consistent,
            confidence: Some(0.93),
            reason: None,
        }),
        false,
    );

    assert_eq!(outcome.decision, VerificationDecision::Activate);
    assert_eq!(outcome.layers[2].outcome, LayerOutcome::Pass);
    assert_eq!(outcome.confidence, Some(0.93));
}

#[test]
fn 语义核验判为不一致转人工复核() {
    let (deterministic, structural) = 全部通过();
    let outcome = vp_domain::knowledge::verify(
        &deterministic,
        &structural,
        语义核验结论::判定(SemanticOutcome {
            verdict: vp_domain::knowledge::SemanticVerdict::Inconsistent,
            confidence: None,
            reason: None,
        }),
        false,
    );

    assert_eq!(outcome.decision, VerificationDecision::FlagForReview);
}

#[test]
fn 语义核验无升级权() {
    // 硬约束一：模型判别「一致」不能单独把条目判为 active。
    // 这里让确定性核验不通过——即使语义层说一致，也不该生效。
    let (mut deterministic, structural) = 全部通过();
    deterministic.chunk_traceable = false;

    let outcome = vp_domain::knowledge::verify(
        &deterministic,
        &structural,
        语义核验结论::判定(SemanticOutcome {
            verdict: vp_domain::knowledge::SemanticVerdict::Consistent,
            confidence: Some(0.99),
            reason: None,
        }),
        false,
    );

    assert_ne!(outcome.decision, VerificationDecision::Activate);
    assert_eq!(outcome.decision, VerificationDecision::Reject);
}

#[test]
fn 语义核验只在前后两层通过后运行() {
    // 硬约束二：不可溯源的内容不值得花费模型调用。
    let (mut deterministic, structural) = 全部通过();
    deterministic.parsed_ok = false;

    let outcome = vp_domain::knowledge::verify(
        &deterministic,
        &structural,
        语义核验结论::判定(SemanticOutcome {
            verdict: vp_domain::knowledge::SemanticVerdict::Consistent,
            confidence: Some(0.99),
            reason: None,
        }),
        false,
    );

    let l2 = outcome
        .layers
        .iter()
        .find(|record| record.layer == VerificationLayer::L2)
        .expect("应有 L2 记录");
    assert_eq!(
        l2.outcome,
        LayerOutcome::Skipped,
        "L0 未通过时不得运行语义核验"
    );
}

#[test]
fn 高敏感条目必须人工裁决() {
    let (deterministic, structural) = 全部通过();
    let outcome = vp_domain::knowledge::verify(
        &deterministic,
        &structural,
        语义核验结论::判定(SemanticOutcome {
            verdict: vp_domain::knowledge::SemanticVerdict::Consistent,
            confidence: Some(0.99),
            reason: None,
        }),
        true,
    );

    assert_eq!(
        outcome.decision,
        VerificationDecision::FlagForReview,
        "触发人工的条目不得自动生效"
    );
    assert_eq!(outcome.confidence, Some(0.99));
}

#[test]
fn 逐层记录可以拼成核验摘要() {
    let records = vec![
        vp_domain::knowledge::VerificationRecord::new(
            VerificationLayer::L0,
            LayerOutcome::Pass,
            None,
        ),
        vp_domain::knowledge::VerificationRecord::new(
            VerificationLayer::L1,
            LayerOutcome::Pass,
            None,
        ),
        vp_domain::knowledge::VerificationRecord::new(
            VerificationLayer::L2,
            LayerOutcome::Skipped,
            None,
        ),
    ];

    assert_eq!(
        vp_domain::knowledge::summary_of(&records),
        "L0:pass,L1:pass,L2:skip",
        "核验摘要的格式见 docs/kernel.md §2.7.5"
    );
}
