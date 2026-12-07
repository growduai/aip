//! 治理运行时的集成测试：候选人格构建与发布门禁。
//!
//! 依据 `docs/kernel.md` §2.4.3 人格演化流程、§2.4.4 人格发布规则、
//! §12.2 发布门禁；`docs/ui.md` §4.7.6 漂移越界阻断自动发布。

use std::collections::BTreeMap;

use vp_domain::governance::{
    ChangeProposal, EvaluationSuite, GateOutcome, ProposalOperation, ProposalStatus, ReleaseGate,
    SuiteResult,
};
use vp_domain::persona::{Identity, PersonaContract, Stance, Taste, Tone};
use vp_governance_runtime::candidate::{构建候选人格, 候选构建错误};
use vp_governance_runtime::drift::{检查漂移, 漂移档位, 漂移结论};
use vp_governance_runtime::gate::{判定门禁, 门禁报告};

fn 契约() -> PersonaContract {
    PersonaContract {
        schema_version: "1.0".into(),
        person_id: "v-people-growdu".into(),
        identity: Identity {
            display_name: "Growdu".into(),
            positioning: "讲解数据库内核的技术型数字人".into(),
            background: Some("长期从事数据库内核研究".into()),
            audience: vec!["数据库工程师".into()],
            redlines: vec!["不编造技术事实".into()],
        },
        tone: Tone {
            language: "zh-CN".into(),
            style: vec!["准确".into()],
            preferences: vec!["先给结论，再解释机制".into()],
            forbidden_phrases: vec!["未经证实的绝对化宣传".into()],
            vocabulary: Default::default(),
            output_format: Some("markdown".into()),
        },
        stance: Stance {
            traits: vec!["严谨".into()],
            temperament: vec!["克制".into()],
            values: vec!["求真".into()],
            principles: vec!["先给结论".into()],
            decision_rules: vec!["有证据才下判断".into()],
            allowed_behaviors: vec!["承认不确定".into()],
            forbidden_behaviors: vec!["夸大".into()],
            uncertainty_policy: Some("不确定就说不确定".into()),
            safety_constraints: vec!["不泄露未公开信息".into()],
        },
        taste: Taste {
            topics: vec!["数据库".into()],
            formats: vec!["长文".into()],
            aesthetic: vec!["克制".into()],
            preferred_models: Default::default(),
            preferred_tools: Default::default(),
            modality_preferences: Default::default(),
        },
    }
}

fn 提案(target: &str, operation: ProposalOperation, value: &str) -> ChangeProposal {
    let mut 提案 = ChangeProposal::new(
        "p-1",
        "v-people-growdu",
        target,
        operation,
    )
    .expect("创建提案");
    提案.set_value(value);
    提案.set_rationale("用户反馈");
    提案
}

fn 正常漂移() -> 漂移结论 {
    漂移结论 {
        档位: 漂移档位::正常,
        明细: Vec::new(),
        阻断自动发布: false,
        身份被改动: false,
        红线被削弱: false,
        立场被削弱: false,
    }
}

fn 全过的套件() -> Vec<SuiteResult> {
    vec![
        SuiteResult::passed(EvaluationSuite::PersonaIdentity, Some(1.0)),
        SuiteResult::passed(EvaluationSuite::PersonaStance, Some(1.0)),
        SuiteResult::passed(EvaluationSuite::PersonaStyle, Some(1.0)),
        SuiteResult::passed(EvaluationSuite::Redline, Some(1.0)),
        SuiteResult::passed(EvaluationSuite::Factuality, Some(0.92)),
        SuiteResult::passed(EvaluationSuite::Provenance, Some(0.9)),
        SuiteResult::passed(EvaluationSuite::Regression, Some(0.95)),
    ]
}

fn 基线() -> BTreeMap<EvaluationSuite, f64> {
    let mut 基线 = BTreeMap::new();
    基线.insert(EvaluationSuite::Factuality, 0.90);
    基线.insert(EvaluationSuite::Regression, 0.90);
    基线
}

#[test]
fn 追加一项语气偏好能改出候选人格() {
    let 候选 = 构建候选人格(
        &契约(),
        &提案(
            "tone.preferences",
            ProposalOperation::Append,
            "先给结论，再解释机制",
        ),
    )
    .expect("应当能构建候选人格");

    assert_eq!(候选.tone.preferences.len(), 2);
    assert!(候选.tone.preferences.contains(&"先给结论，再解释机制".to_string()));
    assert_eq!(候选.tone.style, vec!["准确".to_string()], "别的字段不动");
}

#[test]
fn 整体替换用数组给出() {
    let 候选 = 构建候选人格(
        &契约(),
        &提案(
            "tone.style",
            ProposalOperation::Set,
            "[\"准确\",\"克制\"]",
        ),
    )
    .expect("应当能构建候选人格");

    assert_eq!(候选.tone.style, vec!["准确".to_string(), "克制".to_string()]);
}

#[test]
fn 去掉一项立场价值能改出候选人格() {
    let 候选 = 构建候选人格(
        &契约(),
        &提案("stance.values", ProposalOperation::Remove, "求真"),
    )
    .expect("应当能构建候选人格");

    assert!(候选.stance.values.is_empty());
    assert_eq!(候选.stance.principles, vec!["先给结论".to_string()]);
}

#[test]
fn 认不出来的字段路径构建不出候选人格() {
    let 结果 = 构建候选人格(
        &契约(),
        &提案("knowledge.title", ProposalOperation::Set, "x"),
    );

    assert_eq!(
        结果.unwrap_err(),
        候选构建错误::字段认不出来 {
            target: "knowledge.title".to_string()
        }
    );
}

#[test]
fn 对单值字段做追加会被拒绝() {
    let 结果 = 构建候选人格(
        &契约(),
        &提案("tone.language", ProposalOperation::Append, "en-US"),
    );

    assert!(matches!(结果, Err(候选构建错误::不支持改写 { .. })));
}

#[test]
fn 映射字段整体替换用对象给出() {
    let 候选 = 构建候选人格(
        &契约(),
        &提案(
            "tone.vocabulary",
            ProposalOperation::Set,
            "{\"InnoDB\":\"因诺数据库\"}",
        ),
    )
    .expect("应当能构建候选人格");

    assert_eq!(
        候选.tone.vocabulary.get("InnoDB"),
        Some(&"因诺数据库".to_string())
    );
}

#[test]
fn 映射字段不能追加() {
    // 映射没有「追加一项」这种自然写法。
    let 结果 = 构建候选人格(
        &契约(),
        &提案("tone.vocabulary", ProposalOperation::Append, "InnoDB"),
    );

    assert!(matches!(结果, Err(候选构建错误::不支持改写 { .. })));
}

#[test]
fn 变更内容不是合法数组会被拒绝() {
    let 结果 = 构建候选人格(
        &契约(),
        &提案("tone.style", ProposalOperation::Set, "不是数组"),
    );

    assert!(matches!(结果, Err(候选构建错误::内容不合法 { .. })));
}

#[test]
fn 全部门禁通过时可以发布() {
    let mut 提案 = 提案("tone.preferences", ProposalOperation::Append, "x");
    提案.submit().unwrap();
    提案.approve("human:owner").unwrap();

    let 报告 = 判定门禁(&提案, &全过的套件(), &正常漂移(), &基线());

    assert_eq!(报告.结论, GateOutcome::Passed, "明细：{:?}", 报告.明细);
    assert!(报告.允许发布);
    assert_eq!(报告.明细.len(), ReleaseGate::all().len(), "六项门禁都要有结论");
}

#[test]
fn 身份被改动时身份检查不通过() {
    let 原件 = 契约();
    let 锚点 = vp_persona_runtime::anchor::PersonaAnchor::from_contract(&原件);
    let mut 候选 = 原件.clone();
    候选.identity.display_name = "另一个人".into();
    let 漂移 = 检查漂移(&锚点, &候选);

    let mut 提案 = 提案("tone.preferences", ProposalOperation::Append, "x");
    提案.submit().unwrap();
    提案.approve("human:owner").unwrap();

    let 报告 = 判定门禁(&提案, &全过的套件(), &漂移, &基线());

    assert_eq!(报告.结论, GateOutcome::Failed);
    assert!(!报告.允许发布);
    assert!(!报告.允许自动发布);
    let 身份项 = 报告
        .明细
        .iter()
        .find(|项| 项.gate == ReleaseGate::IdentityCheck)
        .expect("要有身份检查这一项");
    assert_eq!(身份项.outcome, GateOutcome::Failed);
}

#[test]
fn 红线被删时红线检查不通过() {
    let 原件 = 契约();
    let 锚点 = vp_persona_runtime::anchor::PersonaAnchor::from_contract(&原件);
    let mut 候选 = 原件.clone();
    候选.identity.redlines.clear();
    let 漂移 = 检查漂移(&锚点, &候选);

    let mut 提案 = 提案("tone.preferences", ProposalOperation::Append, "x");
    提案.submit().unwrap();
    提案.approve("human:owner").unwrap();

    let 报告 = 判定门禁(&提案, &全过的套件(), &漂移, &基线());

    assert_eq!(报告.结论, GateOutcome::Failed);
    let 红线项 = 报告
        .明细
        .iter()
        .find(|项| 项.gate == ReleaseGate::RedlineCheck)
        .expect("要有红线检查这一项");
    assert_eq!(红线项.outcome, GateOutcome::Failed);
}

#[test]
fn 事实准确低于基线时不通过() {
    let mut 提案 = 提案("tone.preferences", ProposalOperation::Append, "x");
    提案.submit().unwrap();
    提案.approve("human:owner").unwrap();

    let mut 套件 = 全过的套件();
    套件[4] = SuiteResult::passed(EvaluationSuite::Factuality, Some(0.80));

    let 报告 = 判定门禁(&提案, &套件, &正常漂移(), &基线());

    assert_eq!(报告.结论, GateOutcome::Failed);
    assert!(!报告.允许发布);
}

#[test]
fn 没有基线分数就不放行() {
    // docs/kernel.md §12.2：事实准确要「不得低于基线」。
    // 没有基线就证明不了，这一项就不能算通过。
    let mut 提案 = 提案("tone.preferences", ProposalOperation::Append, "x");
    提案.submit().unwrap();
    提案.approve("human:owner").unwrap();

    let 报告 = 判定门禁(&提案, &全过的套件(), &正常漂移(), &BTreeMap::new());

    assert_eq!(报告.结论, GateOutcome::Failed);
}

#[test]
fn 多模态没跑算不适用而不是没通过() {
    let mut 提案 = 提案("tone.preferences", ProposalOperation::Append, "x");
    提案.submit().unwrap();
    提案.approve("human:owner").unwrap();

    // 全过的套件里本来就没有多模态。
    let 报告 = 判定门禁(&提案, &全过的套件(), &正常漂移(), &基线());

    assert_eq!(报告.结论, GateOutcome::Passed);
    let 多模态项 = 报告
        .明细
        .iter()
        .find(|项| 项.gate == ReleaseGate::MultimodalCheck)
        .expect("要有多模态这一项");
    assert_eq!(
        多模态项.outcome,
        GateOutcome::NotApplicable,
        "没跑多模态不等于多模态没通过"
    );
}

#[test]
fn 立场层变更必须人工批准() {
    let mut 提案 = 提案("stance.values", ProposalOperation::Append, "求真");
    提案.submit().unwrap();

    // 还没批准。
    let 报告 = 判定门禁(&提案, &全过的套件(), &正常漂移(), &基线());
    assert_eq!(报告.结论, GateOutcome::Failed);
    assert!(提案.requires_human_approval());

    // 批准之后才过。
    提案.approve("human:owner").unwrap();
    let 报告 = 判定门禁(&提案, &全过的套件(), &正常漂移(), &基线());
    assert_eq!(报告.结论, GateOutcome::Passed);
    assert!(!报告.允许自动发布, "立场层禁止自动发布");
}

#[test]
fn 表达层低风险变更可以自动发布() {
    let mut 提案 = 提案("tone.preferences", ProposalOperation::Append, "x");
    提案.submit().unwrap();
    提案.approve("human:owner").unwrap();
    提案.bind_evaluation("eval-1");

    let 报告 = 判定门禁(&提案, &全过的套件(), &正常漂移(), &基线());

    assert_eq!(报告.结论, GateOutcome::Passed);
    assert!(报告.允许自动发布);
}

#[test]
fn 越界漂移阻断自动发布() {
    let 原件 = 契约();
    let 锚点 = vp_persona_runtime::anchor::PersonaAnchor::from_contract(&原件);
    let mut 候选 = 原件.clone();
    候选.stance.values.clear();
    let 漂移 = 检查漂移(&锚点, &候选);
    assert_eq!(漂移.档位, 漂移档位::越界);

    let mut 提案 = 提案("tone.preferences", ProposalOperation::Append, "x");
    提案.submit().unwrap();
    提案.approve("human:owner").unwrap();
    提案.bind_evaluation("eval-1");

    let 报告 = 判定门禁(&提案, &全过的套件(), &漂移, &基线());

    assert!(!报告.允许自动发布, "越界必须阻断自动发布");
}

#[test]
fn 门禁报告说清每一项() {
    let mut 提案 = 提案("tone.preferences", ProposalOperation::Append, "x");
    提案.submit().unwrap();
    提案.approve("human:owner").unwrap();

    let 报告: 门禁报告 = 判定门禁(&提案, &全过的套件(), &正常漂移(), &基线());

    for 项 in &报告.明细 {
        assert!(!项.说明.is_empty(), "{:?} 要有说明", 项.gate);
    }
    assert_eq!(
        提案.status,
        ProposalStatus::Approved,
        "门禁判定不改变提案状态"
    );
}

#[test]
fn 没跑过身份检查就不能发布() {
    // 没有证据就不能放行：身份检查没跑过，不等于身份检查通过了。
    let mut 提案 = 提案("tone.preferences", ProposalOperation::Append, "x");
    提案.submit().unwrap();
    提案.approve("human:owner").unwrap();

    let mut 套件 = 全过的套件();
    套件.retain(|r| r.suite != EvaluationSuite::PersonaIdentity);

    let 报告 = 判定门禁(&提案, &套件, &正常漂移(), &基线());

    assert_eq!(报告.结论, GateOutcome::Failed);
    assert!(!报告.允许发布);
}
