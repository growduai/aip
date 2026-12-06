//! 知识条目模型的行为契约。
//!
//! 这一层从 crate 外部使用公开 API，验证条目、核验与生命周期之间的衔接：
//! 导入的条目如何被核验、核验结论如何改写条目状态、条目如何落回可持久化的形状。

use vp_domain::knowledge::{
    verify, DeterministicChecks, KnowledgeChunk, KnowledgeItem, KnowledgeLifecycle,
    KnowledgeSource, LayerOutcome, SemanticOutcome, SemanticVerdict, Sensitivity,
    StructuralChecks, VerificationDecision, VerificationLayer, VerificationStatus, Verifier,
    语义核验结论,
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

fn 条目() -> KnowledgeItem {
    KnowledgeItem::new(
        "person-1",
        "k-1",
        "Rust 所有权",
        "技术笔记",
        "所有权是 Rust 的核心概念。",
        "file:///notes/rust.md",
    )
    .expect("条目参数应当合法")
}

#[test]
fn 导入的条目停在候选态等待核验() {
    let item = 条目();

    assert_eq!(item.lifecycle, KnowledgeLifecycle::Candidate);
    assert_eq!(item.verification_status, VerificationStatus::Unverified);
    assert_eq!(item.version, 1);
    assert_eq!(item.sensitivity, Sensitivity::Normal);
    assert_eq!(item.source_uri, "file:///notes/rust.md");
}

#[test]
fn 归档与驳回都是终态() {
    assert!(KnowledgeLifecycle::Rejected.is_terminal());
    assert!(KnowledgeLifecycle::Archived.is_terminal());
    assert!(KnowledgeLifecycle::Rejected
        .allowed_transitions()
        .is_empty());
    assert!(KnowledgeLifecycle::Archived.allowed_transitions().is_empty());
}

#[test]
fn 候选条目必须先进入核验态() {
    let mut item = 条目();

    assert!(item.transition_to(KnowledgeLifecycle::Active).is_err());
    assert_eq!(item.lifecycle, KnowledgeLifecycle::Candidate);

    item.transition_to(KnowledgeLifecycle::Validating).unwrap();
    assert_eq!(item.lifecycle, KnowledgeLifecycle::Validating);
}

#[test]
fn 核验通过的条目写入核验摘要并生效() {
    let mut item = 条目();
    item.transition_to(KnowledgeLifecycle::Validating).unwrap();

    let (deterministic, structural) = 全部通过();
    let outcome = verify(&deterministic, &structural, 语义核验结论::未启用, false);
    item.apply_verification(&outcome).unwrap();

    assert_eq!(item.lifecycle, KnowledgeLifecycle::Active);
    assert_eq!(item.verification_status, VerificationStatus::Passed);
    assert_eq!(
        item.verification_layers.as_deref(),
        Some("L0:pass,L1:pass,L2:skip,L3:n/a")
    );
    assert_eq!(item.verifier, Some(Verifier::Deterministic));
    assert!(item.verified_at.is_some());
    assert_eq!(item.confidence, None, "未启用语义核验时没有置信度");
}

#[test]
fn 语义核验跑过之后核验人是模型() {
    let mut item = 条目();
    item.transition_to(KnowledgeLifecycle::Validating).unwrap();

    let (deterministic, structural) = 全部通过();
    let outcome = verify(
        &deterministic,
        &structural,
        语义核验结论::判定(SemanticOutcome {
            verdict: SemanticVerdict::Consistent,
            confidence: Some(0.91),
            reason: None,
        }),
        false,
    );
    item.apply_verification(&outcome).unwrap();

    assert_eq!(item.verifier, Some(Verifier::Model));
    assert_eq!(item.confidence, Some(0.91));
}

#[test]
fn 不可溯源的条目被驳回并停在终态() {
    let mut item = 条目();
    item.transition_to(KnowledgeLifecycle::Validating).unwrap();

    let (mut deterministic, structural) = 全部通过();
    deterministic.chunk_traceable = false;
    let outcome = verify(&deterministic, &structural, 语义核验结论::未启用, false);
    item.apply_verification(&outcome).unwrap();

    assert_eq!(item.lifecycle, KnowledgeLifecycle::Rejected);
    assert!(item.lifecycle.is_terminal());
    assert_eq!(item.verification_status, VerificationStatus::Rejected);
}

#[test]
fn 元数据不全的条目退回候选继续补全() {
    let mut item = 条目();
    item.transition_to(KnowledgeLifecycle::Validating).unwrap();

    let (deterministic, mut structural) = 全部通过();
    structural.metadata_complete = false;
    let outcome = verify(&deterministic, &structural, 语义核验结论::未启用, false);
    item.apply_verification(&outcome).unwrap();

    assert_eq!(item.lifecycle, KnowledgeLifecycle::Candidate);
    assert_eq!(item.verification_status, VerificationStatus::Unverified);
}

#[test]
fn 待人工复核的条目停在核验中等待裁决() {
    let mut item = 条目();
    item.transition_to(KnowledgeLifecycle::Validating).unwrap();

    let (deterministic, structural) = 全部通过();
    let outcome = verify(&deterministic, &structural, 语义核验结论::未启用, true);
    assert_eq!(outcome.decision, VerificationDecision::FlagForReview);
    item.apply_verification(&outcome).unwrap();

    assert_eq!(item.lifecycle, KnowledgeLifecycle::Validating);
    assert_eq!(item.verification_status, VerificationStatus::Flagged);

    let l3 = outcome
        .layers
        .iter()
        .find(|record| record.layer == VerificationLayer::L3)
        .expect("应有 L3 记录");
    assert_eq!(l3.outcome, LayerOutcome::Pending);
}

#[test]
fn 人工裁决把条目推进到终态() {
    let mut item = 条目();
    item.transition_to(KnowledgeLifecycle::Validating).unwrap();
    item.record_human_review(true, Some("editor-1")).unwrap();

    assert_eq!(item.lifecycle, KnowledgeLifecycle::Active);
    assert_eq!(item.verification_status, VerificationStatus::Passed);
    assert_eq!(item.verifier, Some(Verifier::HumanBy("editor-1".to_string())));
}

#[test]
fn 核验后逐层明细跟着条目走() {
    // 明细是「为什么」的落点：只有摘要串，用户问「为什么 L0 没过」就答不上来。
    let mut item = 条目();
    item.transition_to(KnowledgeLifecycle::Validating).unwrap();

    let (deterministic, structural) = 全部通过();
    let outcome = verify(&deterministic, &structural, 语义核验结论::未启用, false);
    item.apply_verification(&outcome).unwrap();

    assert_eq!(item.verification_details.len(), 4, "四层各留一条明细");
    let l0 = item
        .verification_details
        .iter()
        .find(|record| record.layer == VerificationLayer::L0)
        .expect("应有 L0 明细");
    assert_eq!(l0.outcome, LayerOutcome::Pass);
    assert_eq!(
        l0.verifier,
        Some(Verifier::Deterministic),
        "L0 是确定性判据，核验人是判据不是人"
    );
    assert!(l0.verified_at.is_some(), "跑过的层要有核验时间");
}

#[test]
fn 没跑过的层没有核验人() {
    // L2 没启用就没人核过它——挂个核验人等于说「有人核过这一层」。
    let mut item = 条目();
    item.transition_to(KnowledgeLifecycle::Validating).unwrap();

    let (deterministic, structural) = 全部通过();
    let outcome = verify(&deterministic, &structural, 语义核验结论::未启用, false);
    item.apply_verification(&outcome).unwrap();

    let l2 = item
        .verification_details
        .iter()
        .find(|record| record.layer == VerificationLayer::L2)
        .expect("应有 L2 明细");
    assert_eq!(l2.outcome, LayerOutcome::Skipped);
    assert_eq!(l2.verifier, None, "没跑过的层没有核验人");
    assert_eq!(l2.verified_at, None, "没跑过的层没有核验时间");
}

#[test]
fn 人工裁决把明细与摘要一起改掉() {
    // 只改状态不改摘要，库里就会留下「状态通过、摘要 L3:pending」这种自相矛盾。
    let mut item = 条目();
    item.transition_to(KnowledgeLifecycle::Validating).unwrap();

    let (deterministic, structural) = 全部通过();
    let outcome = verify(&deterministic, &structural, 语义核验结论::未启用, true);
    item.apply_verification(&outcome).unwrap();
    assert_eq!(
        item.verification_layers.as_deref(),
        Some("L0:pass,L1:pass,L2:skip,L3:pending"),
        "裁决前摘要说 L3 待裁决"
    );

    item.record_human_review(true, Some("editor-1")).unwrap();

    assert_eq!(
        item.verification_layers.as_deref(),
        Some("L0:pass,L1:pass,L2:skip,L3:pass"),
        "裁决后摘要要跟着改"
    );
    let l3 = item
        .verification_details
        .iter()
        .find(|record| record.layer == VerificationLayer::L3)
        .expect("应有 L3 明细");
    assert_eq!(l3.outcome, LayerOutcome::Pass);
    assert_eq!(l3.verifier, Some(Verifier::HumanBy("editor-1".to_string())));
    assert!(l3.verified_at.is_some(), "裁决要有时间");
    assert!(
        l3.note.as_deref().unwrap_or_default().contains("已触发人工裁决"),
        "触发人工的理由要留着——裁决结论不替它回答「为什么进了复核队列」"
    );
}

#[test]
fn 人工驳回也把摘要改成不通过() {
    let mut item = 条目();
    item.transition_to(KnowledgeLifecycle::Validating).unwrap();

    let (deterministic, structural) = 全部通过();
    let outcome = verify(&deterministic, &structural, 语义核验结论::未启用, true);
    item.apply_verification(&outcome).unwrap();

    item.record_human_review(false, None).unwrap();

    assert_eq!(
        item.verification_layers.as_deref(),
        Some("L0:pass,L1:pass,L2:skip,L3:fail"),
        "驳回后摘要说 L3 未通过"
    );
    assert_eq!(item.verification_status, VerificationStatus::Rejected);
}

#[test]
fn 核验不通过时判据逐条结果写进明细() {
    // L0 没过要说清是哪几条判据没过——这是「为什么」的落点。
    let mut item = 条目();
    item.transition_to(KnowledgeLifecycle::Validating).unwrap();

    let (deterministic, mut structural) = 全部通过();
    structural.metadata_complete = false;
    structural.validity_fields_present = false;
    let outcome = verify(&deterministic, &structural, 语义核验结论::未启用, false);
    item.apply_verification(&outcome).unwrap();

    let l1 = item
        .verification_details
        .iter()
        .find(|record| record.layer == VerificationLayer::L1)
        .expect("应有 L1 明细");
    assert_eq!(l1.outcome, LayerOutcome::Fail);
    let 说明 = l1.note.clone().unwrap_or_default();
    assert!(
        说明.contains("元数据不完整") && 说明.contains("时效字段缺失"),
        "判据逐条结果要写进说明，实际：{说明}"
    );
}

#[test]
fn 高敏感条目默认要求人工裁决() {
    let mut item = 条目();
    item.sensitivity = Sensitivity::High;

    assert!(item.requires_human_review());
    item.transition_to(KnowledgeLifecycle::Validating).unwrap();

    let (deterministic, structural) = 全部通过();
    let outcome = verify(&deterministic, &structural, 语义核验结论::未启用, item.requires_human_review());
    assert_eq!(outcome.decision, VerificationDecision::FlagForReview);
}

#[test]
fn 条目可以序列化成与数据库同形的形状() {
    let item = 条目();
    let json = serde_json::to_value(&item).unwrap();

    assert_eq!(json.get("knowledge_id").unwrap(), "k-1");
    assert_eq!(json.get("person_id").unwrap(), "person-1");
    assert_eq!(json.get("title").unwrap(), "Rust 所有权");
    assert_eq!(json.get("type").unwrap(), "技术笔记");
    assert_eq!(json.get("lifecycle").unwrap(), "candidate");
    assert_eq!(json.get("verification_status").unwrap(), "unverified");
    assert_eq!(json.get("version").unwrap(), 1);
    assert_eq!(json.get("sensitivity").unwrap(), "normal");
    assert!(json.get("confidence").is_none(), "未核验的条目不应带置信度");
}

#[test]
fn 条目可以原样序列化并还原() {
    let mut item = 条目();
    item.transition_to(KnowledgeLifecycle::Validating).unwrap();
    let (deterministic, structural) = 全部通过();
    let outcome = verify(&deterministic, &structural, 语义核验结论::未启用, false);
    item.apply_verification(&outcome).unwrap();

    let restored: KnowledgeItem = serde_json::from_str(&serde_json::to_string(&item).unwrap()).unwrap();
    assert_eq!(restored, item);
}

#[test]
fn 切片必须能回溯到原文位置() {
    let chunk = KnowledgeChunk::new("c-1", "k-1", 0, "所有权是 Rust 的核心概念。", Some(0), Some(30))
        .expect("切片参数应当合法");
    assert!(chunk.is_traceable());
    assert_eq!(chunk.knowledge_id, "k-1");

    let 不可回溯 = KnowledgeChunk::new("c-2", "k-1", 1, "第二段", None, None).unwrap();
    assert!(!不可回溯.is_traceable());
}

#[test]
fn 来源记录保留导入时的定位信息() {
    let source = KnowledgeSource::new(
        "s-1",
        "k-1",
        "file:///notes/rust.md",
        Some("#所有权".to_string()),
        Some("Rust 笔记".to_string()),
        Some("a".repeat(64)),
    );

    assert_eq!(source.uri, "file:///notes/rust.md");
    assert_eq!(source.locator.as_deref(), Some("#所有权"));
    assert_eq!(source.sha256.as_ref().map(|s| s.len()), Some(64));
    assert_eq!(source.knowledge_id, "k-1");
}
