//! 治理运行时的集成测试：反馈分类与变更提案构建。
//!
//! 依据 `docs/kernel.md` §2.4.2 反馈分类、§2.4.3 人格演化流程、
//! `docs/ui.md` §4.7.3 人格进化闭环与 §4.7.4 反馈来源与分类。

use vp_domain::feedback::{FeedbackCategory, FeedbackEvent, FeedbackOwner, FeedbackSource};
use vp_domain::governance::{ChangeProposal, ProposalOperation};
use vp_domain::persona::ChangeLevel;
use vp_governance_runtime::classify::{反馈分类器, 判定依据};
use vp_governance_runtime::proposal::{从反馈构建提案, 从反馈生成提案, 提案构建错误};

fn 反馈(event_id: &str, category: FeedbackCategory, edits: Option<&str>) -> FeedbackEvent {
    let mut event = FeedbackEvent::new(
        event_id,
        "v-people-growdu",
        "answer_edited",
        FeedbackSource::AnswerEdit,
        category,
    )
    .expect("创建反馈");
    event.edits = edits.map(|s| s.to_string());
    event
}

fn 语气反馈() -> FeedbackEvent {
    反馈(
        "f-1",
        FeedbackCategory::Tone,
        Some("开头太啰嗦，先给结论再解释机制"),
    )
}

#[test]
fn 语气类反馈能按关键词判定出来() {
    let 分类器 = 反馈分类器::默认识别器();
    let 结果 = 分类器.分类("开头太啰嗦了，先给结论再解释机制");

    assert_eq!(结果.category, FeedbackCategory::Tone);
    assert_eq!(结果.owner(), FeedbackOwner::Persona);
    assert!(结果.命中规则(), "命中关键词才算机器判定");
    assert!(matches!(结果.basis, 判定依据::关键词 { .. }));
}

#[test]
fn 事实类反馈归知识不进人格提案() {
    let 分类器 = 反馈分类器::默认识别器();
    let 结果 = 分类器.分类("这里的事实说错了，实际情况不是这样");

    assert_eq!(结果.category, FeedbackCategory::Fact);
    assert_eq!(结果.owner(), FeedbackOwner::Knowledge);
    assert!(!结果.category.enters_persona_proposal());
}

#[test]
fn 合规类反馈归治理() {
    let 分类器 = 反馈分类器::默认识别器();
    let 结果 = 分类器.分类("这句话有越权承诺，不该这么讲");

    assert_eq!(结果.category, FeedbackCategory::Compliance);
    assert_eq!(结果.owner(), FeedbackOwner::Governance);
}

#[test]
fn 没命中规则时按会话临时要求处理并标明待人工确认() {
    let 分类器 = 反馈分类器::默认识别器();
    let 结果 = 分类器.分类("嗯嗯");

    // 判不出来就不该放行任何变更：先按不会进提案的那一档处理，
    // 等人在反馈详情里纠正分类。
    assert_eq!(结果.category, FeedbackCategory::SessionPreference);
    assert_eq!(结果.owner(), FeedbackOwner::Session);
    assert!(!结果.命中规则(), "没命中规则就该标明待人工确认");
    assert_eq!(结果.basis, 判定依据::未命中规则);
}

#[test]
fn 从反馈能构建出提案并指向证据() {
    let 提案 = 从反馈构建提案(
        &语气反馈(),
        "p-1",
        "tone.preferences",
        ProposalOperation::Append,
        "先给结论，再解释机制",
        "用户多次反馈开头太啰嗦",
    )
    .expect("应当能构建提案");

    assert_eq!(提案.proposal_id, "p-1");
    assert_eq!(提案.person_id, "v-people-growdu");
    assert_eq!(提案.target, "tone.preferences");
    assert_eq!(提案.scope, "tone");
    assert_eq!(提案.evidence.as_deref(), Some("f-1"), "证据要指向那条反馈");
    assert_eq!(提案.value.as_deref(), Some("先给结论，再解释机制"));
    assert_eq!(提案.rationale.as_deref(), Some("用户多次反馈开头太啰嗦"));
    assert_eq!(提案.level(), Some(ChangeLevel::L3Expression));
}

#[test]
fn 归知识管反馈构建提案会被拒绝() {
    let 事实反馈 = 反馈("f-2", FeedbackCategory::Fact, Some("事实说错了"));

    let 结果 = 从反馈构建提案(
        &事实反馈,
        "p-2",
        "tone.preferences",
        ProposalOperation::Append,
        "x",
        "理由",
    );

    assert!(结果.is_err(), "不归人格管的反馈不该变成人格提案");
    assert_eq!(
        结果.unwrap_err(),
        提案构建错误::反馈不归人格管 {
            event_id: "f-2".to_string(),
            owner: FeedbackOwner::Knowledge,
        }
    );
}

#[test]
fn 会话临时要求永远构建不出人格提案() {
    let 临时反馈 = 反馈(
        "f-3",
        FeedbackCategory::SessionPreference,
        Some("这次先这样"),
    );

    let 结果 = 从反馈构建提案(
        &临时反馈,
        "p-3",
        "tone.preferences",
        ProposalOperation::Append,
        "x",
        "理由",
    );

    assert!(结果.is_err(), "会话临时要求永不进人格提案");
}

#[test]
fn 走完分析反馈到生成提案这两步() {
    let 分类器 = 反馈分类器::默认识别器();
    let 反馈 = 语气反馈();

    // 第一步：分析反馈。
    let 分类 = 分类器.分类(反馈.edits.as_deref().unwrap_or_default());
    assert_eq!(分类.category, FeedbackCategory::Tone);

    // 第二步：生成提案。
    let 提案 = 从反馈生成提案(&反馈, "p-4", "用户多次反馈开头太啰嗦").expect("应当能生成提案");

    assert_eq!(提案.target, "tone.preferences", "语气类落在表达层");
    assert_eq!(提案.scope, "tone");
    assert_eq!(
        提案.value.as_deref(),
        Some("开头太啰嗦，先给结论再解释机制"),
        "变更内容取自反馈原文"
    );
    assert_eq!(提案.evidence.as_deref(), Some("f-1"));
    assert_eq!(提案.level(), Some(ChangeLevel::L3Expression));
}

#[test]
fn 人工纠正过的分类按纠正后的走() {
    // 文本像在抱怨语气，但人已经把它纠正成事实类了。
    // 提案要按纠正后的分类走，不能又被机器初判拉回去。
    let mut 反馈 = 反馈("f-6", FeedbackCategory::Tone, Some("开头太啰嗦"));
    反馈.correct_category(FeedbackCategory::Fact);

    let 结果 = 从反馈生成提案(&反馈, "p-6", "理由");

    assert!(结果.is_err(), "纠正成事实类后不该再变成人格提案");
}

#[test]
fn 自动生成提案时没有原文就构建不出来() {
    let 空反馈 = 反馈("f-5", FeedbackCategory::Tone, None);

    let 结果 = 从反馈生成提案(&空反馈, "p-5", "理由");

    assert_eq!(结果.unwrap_err(), 提案构建错误::缺少变更内容);
}

#[test]
fn 提案状态从草稿开始要走评测才发布() {
    let mut 提案 = 从反馈构建提案(
        &语气反馈(),
        "p-6",
        "tone.preferences",
        ProposalOperation::Append,
        "先给结论",
        "理由",
    )
    .expect("应当能构建提案");

    assert_eq!(提案.status, vp_domain::governance::ProposalStatus::Draft);
    提案.submit().expect("提交应当成功");
    assert_eq!(
        提案.status,
        vp_domain::governance::ProposalStatus::PendingApproval
    );
    assert!(!提案.allows_auto_publish(), "没绑评测记录就不能自动发布");
}

#[test]
fn 提案类型能对上领域模型() {
    // 治理运行时不该另造一套提案：它产出的是领域里的那一个。
    let 提案: ChangeProposal = 从反馈构建提案(
        &语气反馈(),
        "p-7",
        "tone.preferences",
        ProposalOperation::Append,
        "先给结论",
        "理由",
    )
    .expect("应当能构建提案");

    assert_eq!(提案.operation, ProposalOperation::Append);
}

#[test]
fn 人工纠正成立场类后落在立场层() {
    // 机器初判成事实类，人纠正成立场类之后，
    // 提案就该落在立场层——说明运行时用的是纠正后的分类。
    let mut 反馈 = 反馈("f-7", FeedbackCategory::Fact, Some("原则不对"));
    反馈.correct_category(FeedbackCategory::Stance);

    let 提案 = 从反馈生成提案(&反馈, "p-7", "理由").expect("纠正成立场类后应当能建提案");

    assert_eq!(提案.target, "stance.values", "纠正后要落在立场层");
    assert_eq!(提案.scope, "stance");
    assert_eq!(提案.level(), Some(ChangeLevel::L1Stance));
}
