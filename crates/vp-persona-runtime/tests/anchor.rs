//! Persona Anchor、漂移检查与一致性检查的测试。
//!
//! 依据 `docs/kernel.md` §2.4.5：锚点保存数字人的核心身份和不可自动修改的原则，
//! 是人格漂移控制的基准。

mod common;

use common::契约;
use vp_domain::persona::PersonaContract;
use vp_persona_runtime::{
    check_drift, check_output, AnchorDrift, ConsistencyViolation, PersonaAnchor,
};

fn 锚点() -> PersonaAnchor {
    PersonaAnchor::from_contract(&契约())
}

#[test]
fn 锚点包含身份全量与核心立场() {
    let contract = 契约();
    let anchor = PersonaAnchor::from_contract(&contract);

    assert_eq!(anchor.display_name, contract.identity.display_name);
    assert_eq!(anchor.positioning, contract.identity.positioning);
    assert_eq!(anchor.background, contract.identity.background);
    assert_eq!(anchor.redlines, contract.identity.redlines);
    assert_eq!(anchor.values, contract.stance.values);
    assert_eq!(anchor.principles, contract.stance.principles);
    assert_eq!(anchor.safety_constraints, contract.stance.safety_constraints);

    // 锚点不收语气与审美：它们是允许变化的层。
    assert!(
        anchor.values.len() < contract.stance.traits.len() + contract.stance.temperament.len(),
        "锚点只收核心立场，不收性格层"
    );
}

#[test]
fn 锚点可以存成快照再读回() {
    let anchor = 锚点();
    let snapshot = anchor.to_snapshot().expect("生成快照");

    let restored = PersonaAnchor::from_snapshot(&snapshot).expect("读回快照");
    assert_eq!(restored, anchor, "锚点必须能原样往返");
}

#[test]
fn 锚点快照损坏时报错() {
    assert!(
        PersonaAnchor::from_snapshot("{ 不是 json").is_err(),
        "损坏的锚点快照必须报错，不能当作空锚点"
    );
}

#[test]
fn 一致的契约没有漂移() {
    let anchor = 锚点();
    let report = check_drift(&anchor, &契约());

    assert!(!report.is_drifted(), "实际漂移：{:?}", report.drifts);
}

#[test]
fn 改了显示名算身份漂移() {
    let anchor = 锚点();
    let mut contract = 契约();
    contract.identity.display_name = "另一个人".into();

    let report = check_drift(&anchor, &contract);
    assert!(report.has_identity_drift(), "显示名变了必须报身份漂移");
    assert!(report.drifts.iter().any(|d| matches!(
        d,
        AnchorDrift::IdentityChanged { field, .. } if field == "display_name"
    )));
}

#[test]
fn 删掉红线算红线放宽() {
    let anchor = 锚点();
    let mut contract = 契约();
    contract.identity.redlines.clear();

    let report = check_drift(&anchor, &contract);
    assert!(
        report.has_weakened_redlines(),
        "红线被删是放宽，必须报出来：{:?}",
        report.drifts
    );
}

#[test]
fn 新增红线不算放宽() {
    let anchor = 锚点();
    let mut contract = 契约();
    contract.identity.redlines.push("不承诺交付日期".into());

    let report = check_drift(&anchor, &contract);
    assert!(
        !report.has_weakened_redlines(),
        "收紧红线是安全方向，不该报成放宽"
    );
}

#[test]
fn 删掉核心立场算立场弱化() {
    let anchor = 锚点();
    let mut contract = 契约();
    contract.stance.values.clear();

    let report = check_drift(&anchor, &contract);
    assert!(
        report.has_weakened_stance(),
        "核心立场被删必须报出来：{:?}",
        report.drifts
    );
}

#[test]
fn 产出出现禁语时报违规() {
    let contract = 契约();
    let report = check_output(&contract, "这款产品是市面上绝对最好的，未经证实的绝对化宣传");

    assert!(
        report.violations.iter().any(|v| matches!(
            v,
            ConsistencyViolation::ForbiddenPhrase { phrase } if phrase == "未经证实的绝对化宣传"
        )),
        "实际违规：{:?}",
        report.violations
    );
}

#[test]
fn 干净的产出没有违规() {
    let contract = 契约();
    let report = check_output(&contract, "先给结论：日志索引的实现要点有三个。");

    assert!(
        report.violations.is_empty(),
        "实际违规：{:?}",
        report.violations
    );
}

#[test]
fn 红线里的自然语言原则不做机械判定() {
    // 「不编造技术事实」这类红线是自然语言原则，机械匹配只会误判。
    // 它们由评测集与人工审核把关，运行时不得假装能自动判定。
    let contract = 契约();
    let report = check_output(&contract, "这段话里出现了「不编造技术事实」这几个字");

    assert!(
        report.violations.is_empty(),
        "红线文本本身出现在输出里不构成违规：{:?}",
        report.violations
    );
}

#[test]
fn 投影与全量快照是两份不同的东西() {
    let contract = 契约();
    let anchor = PersonaAnchor::from_contract(&contract);

    // 锚点从全量契约提取，与任务投影无关。
    let mut 裁剪契约 = contract.clone();
    裁剪契约.tone.style.clear();
    裁剪契约.taste.topics.clear();

    let 裁剪锚点 = PersonaAnchor::from_contract(&裁剪契约);
    assert_eq!(
        anchor.redlines, 裁剪锚点.redlines,
        "裁剪表达层不影响锚点内容"
    );
    assert_eq!(anchor.values, 裁剪锚点.values);
}

#[test]
fn 锚点不收语气与审美() {
    let contract = PersonaContract {
        identity: Default::default(),
        tone: Default::default(),
        stance: Default::default(),
        taste: Default::default(),
        ..契约()
    };
    let anchor = PersonaAnchor::from_contract(&contract);

    assert!(anchor.redlines.is_empty());
    assert!(anchor.values.is_empty());
}
