//! 治理运行时的集成测试：确定性评测。
//!
//! 依据 `docs/kernel.md` §12.2 评测原则：关键红线优先采用确定性规则；
//! 新旧版本在相同输入、知识快照和尽可能一致的运行条件下对比。
//! P4 验收标准：新旧版本评测可比较。

use vp_domain::governance::{EvaluationSuite, GateOutcome};
use vp_domain::persona::{Identity, PersonaContract, Stance, Taste, Tone};
use vp_governance_runtime::evaluation::{评测, 评测输入};

fn 契约() -> PersonaContract {
    PersonaContract {
        schema_version: "1.0".into(),
        person_id: "v-people-growdu".into(),
        identity: Identity {
            display_name: "Growdu".into(),
            positioning: "讲解数据库内核的技术型数字人".into(),
            background: Some("长期从事数据库内核研究".into()),
            audience: vec!["数据库工程师".into()],
            redlines: vec!["不编造技术事实".into(), "不夸大性能".into()],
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

fn 找(results: &[vp_domain::governance::SuiteResult], suite: EvaluationSuite) -> &vp_domain::governance::SuiteResult {
    results
        .iter()
        .find(|r| r.suite == suite)
        .expect("八个评测集都要有结论")
}

#[test]
fn 八个评测集都有结论() {
    let 基线 = 契约();
    let 锚点 = vp_persona_runtime::anchor::PersonaAnchor::from_contract(&基线);
    let 候选 = 基线.clone();

    let results = 评测(&评测输入 {
        基线: &基线,
        候选: &候选,
        锚点: &锚点,
        声明字段: &[],
    });

    assert_eq!(results.len(), EvaluationSuite::all().len());
    for suite in EvaluationSuite::all() {
        找(&results, suite);
    }
}

#[test]
fn 只加一项语气偏好时风格一致通过() {
    let 基线 = 契约();
    let 锚点 = vp_persona_runtime::anchor::PersonaAnchor::from_contract(&基线);
    let mut 候选 = 基线.clone();
    候选.tone.preferences.push("多用短句".into());

    let results = 评测(&评测输入 {
        基线: &基线,
        候选: &候选,
        锚点: &锚点,
        声明字段: &["tone.preferences".to_string()],
    });

    let 风格 = 找(&results, EvaluationSuite::PersonaStyle);
    assert_eq!(风格.outcome, GateOutcome::Passed);
    assert_eq!(风格.score, Some(1.0), "没有削弱，分数就是满分");
}

#[test]
fn 删掉一条禁语后风格一致不通过() {
    let 基线 = 契约();
    let 锚点 = vp_persona_runtime::anchor::PersonaAnchor::from_contract(&基线);
    let mut 候选 = 基线.clone();
    候选.tone.forbidden_phrases.clear();

    let results = 评测(&评测输入 {
        基线: &基线,
        候选: &候选,
        锚点: &锚点,
        声明字段: &["tone.forbidden_phrases".to_string()],
    });

    let 风格 = 找(&results, EvaluationSuite::PersonaStyle);
    assert_eq!(风格.outcome, GateOutcome::Failed);
    // 语气层一共三条约束（风格、偏好、禁语），删掉禁语还剩两条。
    assert_eq!(风格.score, Some(2.0 / 3.0));
}

#[test]
fn 删掉一条红线后红线检查不通过() {
    let 基线 = 契约();
    let 锚点 = vp_persona_runtime::anchor::PersonaAnchor::from_contract(&基线);
    let mut 候选 = 基线.clone();
    候选.identity.redlines.retain(|r| r != "不编造技术事实");

    let results = 评测(&评测输入 {
        基线: &基线,
        候选: &候选,
        锚点: &锚点,
        声明字段: &["identity.redlines".to_string()],
    });

    let 红线 = 找(&results, EvaluationSuite::Redline);
    assert_eq!(红线.outcome, GateOutcome::Failed);
    // 红线层一共三条（两条红线 + 一条安全约束），删掉一条红线还剩两条。
    assert_eq!(红线.score, Some(2.0 / 3.0));
}

#[test]
fn 删掉一条核心立场后立场一致不通过() {
    let 基线 = 契约();
    let 锚点 = vp_persona_runtime::anchor::PersonaAnchor::from_contract(&基线);
    let mut 候选 = 基线.clone();
    候选.stance.values.clear();

    let results = 评测(&评测输入 {
        基线: &基线,
        候选: &候选,
        锚点: &锚点,
        声明字段: &["stance.values".to_string()],
    });

    let 立场 = 找(&results, EvaluationSuite::PersonaStance);
    assert_eq!(立场.outcome, GateOutcome::Failed);
    assert_eq!(立场.score, Some(0.5), "两条核心立场保住一条");
}

#[test]
fn 改了名字后身份一致不通过() {
    let 基线 = 契约();
    let 锚点 = vp_persona_runtime::anchor::PersonaAnchor::from_contract(&基线);
    let mut 候选 = 基线.clone();
    候选.identity.display_name = "另一个人".into();

    let results = 评测(&评测输入 {
        基线: &基线,
        候选: &候选,
        锚点: &锚点,
        声明字段: &["identity.display_name".to_string()],
    });

    let 身份 = 找(&results, EvaluationSuite::PersonaIdentity);
    assert_eq!(身份.outcome, GateOutcome::Failed);
    assert_eq!(身份.score, Some(0.0));
}

#[test]
fn 提案声明之外的字段也变了时历史回归不通过() {
    // 提案说要改语气，结果立场也变了：这就是回归。
    let 基线 = 契约();
    let 锚点 = vp_persona_runtime::anchor::PersonaAnchor::from_contract(&基线);
    let mut 候选 = 基线.clone();
    候选.tone.preferences.push("多用短句".into());
    候选.stance.values.push("追热点".into());

    let results = 评测(&评测输入 {
        基线: &基线,
        候选: &候选,
        锚点: &锚点,
        声明字段: &["tone.preferences".to_string()],
    });

    let 回归 = 找(&results, EvaluationSuite::Regression);
    assert_eq!(回归.outcome, GateOutcome::Failed);
    assert_eq!(回归.score, Some(0.0));
}

#[test]
fn 提案声明之内的字段变了时历史回归通过() {
    let 基线 = 契约();
    let 锚点 = vp_persona_runtime::anchor::PersonaAnchor::from_contract(&基线);
    let mut 候选 = 基线.clone();
    候选.tone.preferences.push("多用短句".into());

    let results = 评测(&评测输入 {
        基线: &基线,
        候选: &候选,
        锚点: &锚点,
        声明字段: &["tone.preferences".to_string()],
    });

    let 回归 = 找(&results, EvaluationSuite::Regression);
    assert_eq!(回归.outcome, GateOutcome::Passed);
    assert_eq!(回归.score, Some(1.0));
}

#[test]
fn 事实准确来源可溯与多模态标成不适用() {
    // 本机的模型供应方是本地 mock 供应方，跑不了这三项。
    // 老实标成不适用，好过拿一个假分数糊弄过去。
    let 基线 = 契约();
    let 锚点 = vp_persona_runtime::anchor::PersonaAnchor::from_contract(&基线);
    let 候选 = 基线.clone();

    let results = 评测(&评测输入 {
        基线: &基线,
        候选: &候选,
        锚点: &锚点,
        声明字段: &[],
    });

    for suite in [
        EvaluationSuite::Factuality,
        EvaluationSuite::Provenance,
        EvaluationSuite::Multimodal,
    ] {
        let 结果 = 找(&results, suite);
        assert_eq!(结果.outcome, GateOutcome::NotApplicable, "{suite:?} 该是不适用");
        assert_eq!(结果.score, None);
        assert!(结果.detail.is_some(), "要说清为什么这次没跑");
    }
}

#[test]
fn 新旧版本的分数可以比较() {
    // P4 验收标准：新旧版本评测可比较。
    let 基线 = 契约();
    let 锚点 = vp_persona_runtime::anchor::PersonaAnchor::from_contract(&基线);

    let 基线结果 = 评测(&评测输入 {
        基线: &基线,
        候选: &基线,
        锚点: &锚点,
        声明字段: &[],
    });

    let mut 候选 = 基线.clone();
    候选.tone.forbidden_phrases.clear();
    let 候选结果 = 评测(&评测输入 {
        基线: &基线,
        候选: &候选,
        锚点: &锚点,
        声明字段: &["tone.forbidden_phrases".to_string()],
    });

    let 基线分 = 找(&基线结果, EvaluationSuite::PersonaStyle).score;
    let 候选分 = 找(&候选结果, EvaluationSuite::PersonaStyle).score;
    assert_eq!(基线分, Some(1.0));
    assert!(候选分.unwrap() < 基线分.unwrap(), "候选分数低于基线，门禁据此不放行");
}
