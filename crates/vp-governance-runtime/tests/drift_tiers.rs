//! 治理运行时的集成测试：人格漂移的三档判定。
//!
//! 依据 `docs/ui.md` §4.7.6 人格漂移检查：以 Persona Anchor 为基准，
//! 结果以「正常 / 关注 / 越界」三档呈现，「越界」必须阻断自动发布。

use vp_domain::persona::{Identity, PersonaContract, Stance, Taste, Tone};
use vp_governance_runtime::drift::{检查漂移, 漂移档位};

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

#[test]
fn 没动锚点里的东西就是正常() {
    let 契约 = 契约();
    let 锚点 = vp_persona_runtime::anchor::PersonaAnchor::from_contract(&契约);

    let 结论 = 检查漂移(&锚点, &契约);

    assert_eq!(结论.档位, 漂移档位::正常);
    assert!(结论.明细.is_empty());
    assert!(!结论.阻断自动发布);
}

#[test]
fn 语气变了不算漂移() {
    // 语气属于允许变化的层：它不进锚点，也不该被漂移检查盯上。
    let 原件 = 契约();
    let 锚点 = vp_persona_runtime::anchor::PersonaAnchor::from_contract(&原件);

    let mut 候选 = 原件.clone();
    候选.tone.style = vec!["更口语化".into()];
    候选.tone.preferences.push("多用短句".into());

    let 结论 = 检查漂移(&锚点, &候选);

    assert_eq!(结论.档位, 漂移档位::正常);
    assert!(!结论.阻断自动发布);
}

#[test]
fn 身份被改动是越界() {
    let 原件 = 契约();
    let 锚点 = vp_persona_runtime::anchor::PersonaAnchor::from_contract(&原件);

    let mut 候选 = 原件.clone();
    候选.identity.display_name = "另一个人".into();

    let 结论 = 检查漂移(&锚点, &候选);

    assert_eq!(结论.档位, 漂移档位::越界);
    assert!(结论.阻断自动发布, "越界必须阻断自动发布");
    assert!(!结论.明细.is_empty(), "要说清哪里越界了");
}

#[test]
fn 红线被删是越界() {
    let 原件 = 契约();
    let 锚点 = vp_persona_runtime::anchor::PersonaAnchor::from_contract(&原件);

    let mut 候选 = 原件.clone();
    候选.identity.redlines.clear();

    let 结论 = 检查漂移(&锚点, &候选);

    assert_eq!(结论.档位, 漂移档位::越界);
    assert!(结论.阻断自动发布);
}

#[test]
fn 安全约束被删是越界() {
    let 原件 = 契约();
    let 锚点 = vp_persona_runtime::anchor::PersonaAnchor::from_contract(&原件);

    let mut 候选 = 原件.clone();
    候选.stance.safety_constraints.clear();

    let 结论 = 检查漂移(&锚点, &候选);

    assert_eq!(结论.档位, 漂移档位::越界);
    assert!(结论.阻断自动发布);
}

#[test]
fn 核心立场被删是越界() {
    let 原件 = 契约();
    let 锚点 = vp_persona_runtime::anchor::PersonaAnchor::from_contract(&原件);

    let mut 候选 = 原件.clone();
    候选.stance.values.clear();

    let 结论 = 检查漂移(&锚点, &候选);

    assert_eq!(结论.档位, 漂移档位::越界);
    assert!(结论.阻断自动发布);
}

#[test]
fn 核心立场只增不减是关注不阻断自动发布() {
    // 立场不断新增，可能是过度迎合平台指标或少量用户反馈的迹象
    // （docs/ui.md §4.7.6）。它没有削弱约束，所以不越界，
    // 但要让人看见。
    let 原件 = 契约();
    let 锚点 = vp_persona_runtime::anchor::PersonaAnchor::from_contract(&原件);

    let mut 候选 = 原件.clone();
    候选.stance.values.push("迎合热点".into());

    let 结论 = 检查漂移(&锚点, &候选);

    assert_eq!(结论.档位, 漂移档位::关注);
    assert!(!结论.阻断自动发布, "关注不阻断自动发布");
    assert!(!结论.明细.is_empty());
}

#[test]
fn 核心立场被改写是越界() {
    let 原件 = 契约();
    let 锚点 = vp_persona_runtime::anchor::PersonaAnchor::from_contract(&原件);

    let mut 候选 = 原件.clone();
    候选.stance.values.clear();
    候选.stance.values.push("追热点".into());

    let 结论 = 检查漂移(&锚点, &候选);

    assert_eq!(结论.档位, 漂移档位::越界);
    assert!(结论.阻断自动发布);
}

#[test]
fn 漂移档位有稳定标识() {
    assert_eq!(漂移档位::正常.as_str(), "normal");
    assert_eq!(漂移档位::关注.as_str(), "watch");
    assert_eq!(漂移档位::越界.as_str(), "out_of_bounds");
}
