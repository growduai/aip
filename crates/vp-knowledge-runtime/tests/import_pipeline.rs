//! 知识导入流水线与检索的行为测试。
//!
//! 依据 `docs/kernel.md` §2.7.1 的处理流程与 §2.7.4 的分层核验：
//! 导入要经过「清洗 → 切块 → 元数据 → 索引 → 入库 → 核验」，
//! 核验结论决定条目进入生效、驳回、退回候选还是转人工复核。

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use common::{假知识仓储, 假检索仓储};
use vp_domain::knowledge::{
    判别器情况, 语义判别请求, 语义判别器, 语义判别错误, 语义核验安排, KnowledgeLifecycle,
    Sensitivity, SemanticOutcome, SemanticVerdict, VerificationDecision, VerificationStatus,
};
use vp_domain::ports::KnowledgeRepository;
use vp_knowledge_runtime::{ImportRequest, KnowledgeError, KnowledgeRuntime};

/// 假判别器：记下被问了几次、发了什么，回一个固定结论。
///
/// **要能看见「发了什么」**：L2 的隐私规则说只发当前条目与它的来源正文，
/// 这条规则得有个能看见的地方（`docs/kernel.md` §2.7.4 硬约束 3）。
struct 假判别器 {
    次数: AtomicUsize,
    收到的: Mutex<Vec<语义判别请求>>,
    结论: Result<SemanticOutcome, 语义判别错误>,
}

impl 假判别器 {
    fn 一致(置信度: f64) -> Self {
        Self {
            次数: AtomicUsize::new(0),
            收到的: Mutex::new(Vec::new()),
            结论: Ok(SemanticOutcome {
                verdict: SemanticVerdict::Consistent,
                confidence: Some(置信度),
                reason: Some("抽取结果与原文一致".to_string()),
            }),
        }
    }

    fn 不一致() -> Self {
        Self {
            次数: AtomicUsize::new(0),
            收到的: Mutex::new(Vec::new()),
            结论: Ok(SemanticOutcome {
                verdict: SemanticVerdict::Inconsistent,
                confidence: None,
                reason: Some("抽取结果里多了一句原文没有的话".to_string()),
            }),
        }
    }

    fn 调不通() -> Self {
        Self {
            次数: AtomicUsize::new(0),
            收到的: Mutex::new(Vec::new()),
            结论: Err(语义判别错误::模型没成("连不上".to_string())),
        }
    }

    fn 次数(&self) -> usize {
        self.次数.load(Ordering::SeqCst)
    }

    fn 收到(&self) -> Vec<语义判别请求> {
        self.收到的.lock().expect("锁").clone()
    }
}

impl 语义判别器 for 假判别器 {
    fn 情况(&self) -> 判别器情况 {
        判别器情况::本地
    }

    fn 判别(&self, 请求: &语义判别请求) -> Result<SemanticOutcome, 语义判别错误> {
        self.次数.fetch_add(1, Ordering::SeqCst);
        self.收到的.lock().expect("锁").push(请求.clone());
        self.结论.clone()
    }
}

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
fn 语义判为不一致按结论处置() {
    let (仓储, 检索) = 装配();
    let 运行时 = KnowledgeRuntime::new(&仓储, &检索);
    let 判别器 = 假判别器::不一致();

    let outcome = 运行时
        .import_with_semantic(请求(), 语义核验安排::判定(&判别器))
        .expect("导入不应当报错");

    assert_eq!(
        outcome.verification.decision,
        VerificationDecision::FlagForReview,
        "语义判为不一致应当转人工"
    );
    assert_eq!(outcome.verification.confidence, None);
    assert_eq!(判别器.次数(), 1, "L0、L1 都过了，应当问模型一次");
}

#[test]
fn 语义判为一致也只记置信度不越权生效() {
    let (仓储, 检索) = 装配();
    let 运行时 = KnowledgeRuntime::new(&仓储, &检索);
    let 判别器 = 假判别器::一致(0.9);

    let outcome = 运行时
        .import_with_semantic(请求(), 语义核验安排::判定(&判别器))
        .expect("导入不应当报错");

    assert_eq!(outcome.verification.decision, VerificationDecision::Activate);
    assert_eq!(outcome.verification.confidence, Some(0.9));
    assert_eq!(outcome.item.verifier, Some(vp_domain::knowledge::Verifier::Model));
}

#[test]
fn 语义判为一致也把模型给的理由记下来() {
    let (仓储, 检索) = 装配();
    let 运行时 = KnowledgeRuntime::new(&仓储, &检索);
    let 判别器 = 假判别器::一致(0.9);

    let outcome = 运行时
        .import_with_semantic(请求(), 语义核验安排::判定(&判别器))
        .expect("导入不应当报错");

    let l2 = &outcome.verification.layers[2];
    let 说明 = l2.note.as_deref().expect("L2 应当有说明");
    assert!(
        说明.contains("抽取结果与原文一致"),
        "模型给的理由要跟着结论一起记：{说明}"
    );
}

#[test]
fn 只把当前条目与它的来源正文发给判别器() {
    let (仓储, 检索) = 装配();
    let 运行时 = KnowledgeRuntime::new(&仓储, &检索);
    let 判别器 = 假判别器::一致(0.9);
    let mut request = 请求();
    request.content = "第一行\n\n\n第二行".into();

    运行时
        .import_with_semantic(request, 语义核验安排::判定(&判别器))
        .expect("导入不应当报错");

    let 收到 = 判别器.收到();
    assert_eq!(收到.len(), 1, "一次导入问一次");
    let 请求 = &收到[0];
    assert_eq!(请求.来源正文, "第一行\n\n\n第二行", "来源正文是原文");
    assert_eq!(请求.条目正文, "第一行\n\n第二行", "条目正文是清洗之后的样子");
    assert!(
        !请求.条目正文.contains("第二行\n\n第二行"),
        "只发这一条，不发整个知识库"
    );
}

#[test]
fn l1没过不调模型() {
    let (仓储, 检索) = 装配();
    let 运行时 = KnowledgeRuntime::new(&仓储, &检索);
    运行时.import(请求()).expect("第一次导入应当成功");

    // 同一份资料再导一次：L1 判重复，不通过。
    let 判别器 = 假判别器::一致(0.9);
    let mut 重复 = 请求();
    重复.knowledge_id = Some("k-2".into());
    let outcome = 运行时
        .import_with_semantic(重复, 语义核验安排::判定(&判别器))
        .expect("第二次导入不应当报错");

    assert_eq!(
        outcome.verification.decision,
        VerificationDecision::ReturnToCandidate
    );
    assert_eq!(
        判别器.次数(),
        0,
        "L1 没通过就不该花那次模型调用（`docs/kernel.md` §2.7.4 硬约束 2）"
    );
}

#[test]
fn 模型这一趟没成不算通过转人工() {
    let (仓储, 检索) = 装配();
    let 运行时 = KnowledgeRuntime::new(&仓储, &检索);
    let 判别器 = 假判别器::调不通();

    let outcome = 运行时
        .import_with_semantic(请求(), 语义核验安排::判定(&判别器))
        .expect("导入不应当报错");

    assert_eq!(
        outcome.verification.decision,
        VerificationDecision::FlagForReview,
        "用户要求了语义核验却没跑成，不能悄悄放行"
    );
    let l2 = &outcome.verification.layers[2];
    assert_eq!(l2.outcome, vp_domain::knowledge::LayerOutcome::Pending);
    let 说明 = l2.note.as_deref().expect("L2 应当有说明");
    assert!(说明.contains("没跑成"), "要说清是这一趟没跑成：{说明}");
}

#[test]
fn 跳过时把原因记下来不假装跑过() {
    let (仓储, 检索) = 装配();
    let 运行时 = KnowledgeRuntime::new(&仓储, &检索);

    let outcome = 运行时
        .import_with_semantic(
            请求(),
            语义核验安排::跳过("用户禁止把知识内容发往远程".to_string()),
        )
        .expect("导入不应当报错");

    let l2 = &outcome.verification.layers[2];
    assert_eq!(l2.outcome, vp_domain::knowledge::LayerOutcome::Skipped);
    let 说明 = l2.note.as_deref().expect("L2 应当有说明");
    assert!(
        说明.contains("用户禁止把知识内容发往远程"),
        "为什么没跑要说给用户看：{说明}"
    );
    assert_eq!(outcome.verification.confidence, None);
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
