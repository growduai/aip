//! 知识导入流水线与检索的行为测试。
//!
//! 依据 `kernel.md` §2.7.1 的处理流程与 §2.7.4 的分层核验：
//! 导入要经过「清洗 → 切块 → 元数据 → 索引 → 入库 → 核验」，
//! 核验结论决定条目进入生效、驳回、退回候选还是转人工复核。

mod common;

use common::{假知识仓储, 假检索仓储};
use vp_domain::knowledge::{
    KnowledgeLifecycle, Sensitivity, SemanticOutcome, SemanticVerdict, VerificationDecision,
    VerificationStatus,
};
use vp_domain::ports::KnowledgeRepository;
use vp_knowledge_runtime::{ImportRequest, KnowledgeError, KnowledgeRuntime};

fn 请求() -> ImportRequest {
    ImportRequest {
        person_id: "v-people-growdu".into(),
        knowledge_id: Some("k-1".into()),
        title: "Rust 所有权".into(),
        knowledge_type: "技术笔记".into(),
        content: "所有权是 Rust 的核心概念，内存管理与并发安全是另外两个主题。".into(),
        source_uri: "file:///notes/rust.md".into(),
        source_locator: Some("#所有权".into()),
        sensitivity: Sensitivity::Normal,
        valid_from: None,
        valid_until: None,
        needs_human: None,
    }
}

fn 装配() -> (假知识仓储, 假检索仓储) {
    let 仓储 = 假知识仓储::new();
    let 检索 = 假检索仓储::new(仓储.条目表(), 仓储.切片表());
    (仓储, 检索)
}

#[test]
fn 导入后条目切片与来源都落库() {
    let (仓储, 检索) = 装配();
    let 运行时 = KnowledgeRuntime::new(&仓储, &检索);

    let outcome = 运行时.import(请求()).expect("导入应当成功");

    let item = 仓储.load_item("k-1").unwrap().expect("条目应当落库");
    assert_eq!(item.title, "Rust 所有权");
    assert_eq!(item.knowledge_type, "技术笔记");
    assert_eq!(item.source_uri, "file:///notes/rust.md");
    assert_eq!(item.source_locator.as_deref(), Some("#所有权"));
    assert_eq!(item.source_sha256.as_ref().map(|s| s.len()), Some(64));
    assert!(!outcome.chunks.is_empty(), "应当切出片段");
    assert_eq!(
        仓储.list_chunks("k-1").unwrap().len(),
        outcome.chunks.len()
    );
    assert_eq!(仓储.list_sources("k-1").unwrap().len(), 1);
}

#[test]
fn 导入通过的条目直接生效() {
    let (仓储, 检索) = 装配();
    let 运行时 = KnowledgeRuntime::new(&仓储, &检索);

    let outcome = 运行时.import(请求()).expect("导入应当成功");

    assert_eq!(outcome.verification.decision, VerificationDecision::Activate);
    assert_eq!(outcome.item.lifecycle, KnowledgeLifecycle::Active);
    assert_eq!(
        outcome.item.verification_status,
        VerificationStatus::Passed
    );
    assert_eq!(
        outcome.item.verification_layers.as_deref(),
        Some("L0:pass,L1:pass,L2:skip,L3:n/a")
    );
}

#[test]
fn 导入后重建索引() {
    let (仓储, 检索) = 装配();
    let 运行时 = KnowledgeRuntime::new(&仓储, &检索);

    运行时.import(请求()).expect("导入应当成功");

    assert_eq!(检索.重建次数(), 1, "导入完成后应当重建一次索引");
}

#[test]
fn 空内容被拒绝() {
    let (仓储, 检索) = 装配();
    let 运行时 = KnowledgeRuntime::new(&仓储, &检索);
    let mut request = 请求();
    request.content = "   \n\n  ".into();

    let error = 运行时.import(request).unwrap_err();

    assert!(matches!(error, KnowledgeError::EmptyContent));
}

#[test]
fn 重复导入同来源同内容退回候选() {
    let (仓储, 检索) = 装配();
    let 运行时 = KnowledgeRuntime::new(&仓储, &检索);

    运行时.import(请求()).expect("第一次导入应当成功");

    // 同一份资料再导一次：条目标识不同，但来源与内容相同。
    let mut 重复 = 请求();
    重复.knowledge_id = Some("k-2".into());
    let outcome = 运行时.import(重复).expect("第二次导入不应当报错");

    assert_eq!(
        outcome.verification.decision,
        VerificationDecision::ReturnToCandidate,
        "重复内容应当退回候选，而不是生效"
    );
    assert_eq!(outcome.item.lifecycle, KnowledgeLifecycle::Candidate);
    assert_eq!(outcome.item.verification_status, VerificationStatus::Unverified);
}

#[test]
fn 高敏感条目转人工复核() {
    let (仓储, 检索) = 装配();
    let 运行时 = KnowledgeRuntime::new(&仓储, &检索);
    let mut request = 请求();
    request.sensitivity = Sensitivity::High;

    let outcome = 运行时.import(request).expect("导入不应当报错");

    assert_eq!(
        outcome.verification.decision,
        VerificationDecision::FlagForReview
    );
    assert_eq!(
        outcome.item.lifecycle,
        KnowledgeLifecycle::Validating,
        "待人工复核时停在核验中"
    );
    assert_eq!(outcome.item.verification_status, VerificationStatus::Flagged);
}

#[test]
fn 语义核验默认关闭不产生置信度() {
    let (仓储, 检索) = 装配();
    let 运行时 = KnowledgeRuntime::new(&仓储, &检索);

    let outcome = 运行时.import(请求()).expect("导入应当成功");

    assert_eq!(outcome.verification.confidence, None);
    let l2 = outcome
        .verification
        .layers
        .iter()
        .find(|record| record.note.as_deref() == Some("语义核验未启用"))
        .expect("L2 应当记为未启用");
    assert_eq!(l2.outcome, vp_domain::knowledge::LayerOutcome::Skipped);
}

#[test]
fn 传入语义结果后按结论处置() {
    let (仓储, 检索) = 装配();
    let 运行时 = KnowledgeRuntime::new(&仓储, &检索);

    let outcome = 运行时
        .import_with_semantic(
            请求(),
            Some(SemanticOutcome {
                verdict: SemanticVerdict::Inconsistent,
                confidence: None,
            }),
        )
        .expect("导入不应当报错");

    assert_eq!(
        outcome.verification.decision,
        VerificationDecision::FlagForReview,
        "语义判为不一致应当转人工"
    );
    assert_eq!(outcome.verification.confidence, None);
}

#[test]
fn 语义判为一致也只记置信度不越权生效() {
    let (仓储, 检索) = 装配();
    let 运行时 = KnowledgeRuntime::new(&仓储, &检索);

    let outcome = 运行时
        .import_with_semantic(
            请求(),
            Some(SemanticOutcome {
                verdict: SemanticVerdict::Consistent,
                confidence: Some(0.9),
            }),
        )
        .expect("导入不应当报错");

    assert_eq!(outcome.verification.decision, VerificationDecision::Activate);
    assert_eq!(outcome.verification.confidence, Some(0.9));
    assert_eq!(outcome.item.verifier, Some(vp_domain::knowledge::Verifier::Model));
}

#[test]
fn 检索只返回生效且核验通过的条目() {
    let (仓储, 检索) = 装配();
    let 运行时 = KnowledgeRuntime::new(&仓储, &检索);
    运行时.import(请求()).expect("导入应当成功");

    let hits = 运行时
        .retrieve("v-people-growdu", "所有权", 5)
        .expect("检索应当成功");

    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].knowledge_id, "k-1");
    assert_eq!(hits[0].source_uri, "file:///notes/rust.md");
    assert_eq!(hits[0].source_locator.as_deref(), Some("#所有权"));
}

#[test]
fn 待人工复核的条目不进检索结果() {
    let (仓储, 检索) = 装配();
    let 运行时 = KnowledgeRuntime::new(&仓储, &检索);
    let mut request = 请求();
    request.sensitivity = Sensitivity::High;
    运行时.import(request).expect("导入不应当报错");

    let hits = 运行时
        .retrieve("v-people-growdu", "所有权", 5)
        .expect("检索应当成功");

    assert!(hits.is_empty(), "待人工复核的条目不该进对话上下文");
}
