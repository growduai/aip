//! 人格契约的公共 API 契约测试。
//!
//! 这些测试站在「外部使用者」视角，只依赖 `vp_domain::persona` 的公开接口，
//! 保证领域模型对外的形状稳定。

use vp_domain::persona::{
    AssetKind, ChangeLevel, ContractField, Identity, PersonaContract, PersonaRelease,
    ReleaseStatus, Stance, Taste, Tone,
};

fn 有效契约() -> PersonaContract {
    PersonaContract {
        schema_version: "1.0".into(),
        person_id: "v-people-growdu".into(),
        identity: Identity {
            display_name: "Growdu".into(),
            positioning: "讲解数据库内核与分布式系统的技术型数字人".into(),
            background: Some("长期从事数据库内核研究".into()),
            audience: vec!["数据库工程师".into(), "后端工程师".into()],
            redlines: vec!["不编造技术事实".into(), "不泄露未公开信息".into()],
        },
        tone: Tone {
            language: "zh-CN".into(),
            style: vec!["准确".into(), "清晰".into()],
            preferences: vec!["先给结论，再解释机制".into()],
            forbidden_phrases: vec!["未经证实的绝对化宣传".into()],
            vocabulary: [("InnoDB".to_string(), "因诺数据库".to_string())]
                .into_iter()
                .collect(),
            output_format: Some("markdown".into()),
        },
        stance: Stance {
            traits: vec!["严谨".into()],
            temperament: vec!["冷静".into()],
            values: vec!["先保真，再润色".into()],
            principles: vec!["区分事实、推断和观点".into()],
            decision_rules: vec!["证据不足时明确表达不确定性".into()],
            allowed_behaviors: vec!["解释技术机制".into()],
            forbidden_behaviors: vec!["代替用户作决策承诺".into()],
            uncertainty_policy: Some("明确说明不确定的部分".into()),
            safety_constraints: vec!["不输出可被直接利用的漏洞细节".into()],
        },
        taste: Taste {
            topics: vec!["数据库内核".into(), "分布式系统".into()],
            formats: vec!["技术文章".into(), "技术口播".into()],
            aesthetic: vec!["结构清晰".into()],
            preferred_models: vec!["claude-sonnet".into()],
            preferred_tools: vec!["ripgrep".into()],
            modality_preferences: [("article".to_string(), "首选".to_string())]
                .into_iter()
                .collect(),
        },
    }
}

#[test]
fn 契约可以原样序列化并还原() {
    let contract = 有效契约();
    let json = serde_json::to_string(&contract).expect("序列化契约");
    let restored: PersonaContract = serde_json::from_str(&json).expect("反序列化契约");
    assert_eq!(contract, restored, "契约经 JSON 往返后必须完全一致");
}

#[test]
fn 校验拒绝空的名字() {
    let mut contract = 有效契约();
    contract.identity.display_name = "   ".into();
    let err = contract.validate().expect_err("空名字必须被拒绝");
    assert!(matches!(err, vp_domain::persona::ContractError::EmptyDisplayName));
}

#[test]
fn 校验拒绝空的红线() {
    let mut contract = 有效契约();
    contract.identity.redlines.clear();
    let err = contract.validate().expect_err("没有安全边界的契约必须被拒绝");
    assert!(matches!(err, vp_domain::persona::ContractError::EmptyRedlines));
}

#[test]
fn 校验拒绝不支持的schema版本() {
    let mut contract = 有效契约();
    contract.schema_version = "2.0".into();
    let err = contract.validate().expect_err("未知 schema 版本必须被拒绝");
    assert!(matches!(
        err,
        vp_domain::persona::ContractError::UnsupportedSchemaVersion { .. }
    ));
}

#[test]
fn 每个字段的变更等级与裁定表一致() {
    // docs/kernel.md §2.1.2 的 canonical 变更等级表。
    let expected: &[(ChangeLevel, &[ContractField])] = &[
        (
            ChangeLevel::L0Identity,
            &[
                ContractField::IdentityDisplayName,
                ContractField::IdentityPositioning,
                ContractField::IdentityBackground,
                ContractField::IdentityAudience,
                ContractField::IdentityRedlines,
            ],
        ),
        (
            ChangeLevel::L1Stance,
            &[
                ContractField::StanceValues,
                ContractField::StancePrinciples,
                ContractField::StanceDecisionRules,
                ContractField::StanceAllowedBehaviors,
                ContractField::StanceForbiddenBehaviors,
                ContractField::StanceUncertaintyPolicy,
                ContractField::StanceSafetyConstraints,
            ],
        ),
        (
            ChangeLevel::L2Character,
            &[
                ContractField::StanceTraits,
                ContractField::StanceTemperament,
                ContractField::TasteTopics,
                ContractField::TasteFormats,
                ContractField::TasteAesthetic,
            ],
        ),
        (
            ChangeLevel::L3Expression,
            &[
                ContractField::ToneLanguage,
                ContractField::ToneStyle,
                ContractField::TonePreferences,
                ContractField::ToneForbiddenPhrases,
                ContractField::ToneVocabulary,
                ContractField::ToneOutputFormat,
            ],
        ),
        (
            ChangeLevel::L4Capability,
            &[
                ContractField::TastePreferredModels,
                ContractField::TastePreferredTools,
                ContractField::TasteModalityPreferences,
            ],
        ),
    ];

    let all = PersonaContract::all_fields();
    let mut covered = Vec::new();
    for (level, fields) in expected {
        for field in *fields {
            assert_eq!(
                field.change_level(),
                *level,
                "{field:?} 的变更等级与 docs/kernel.md §2.1.2 不一致"
            );
            covered.push(*field);
        }
    }

    assert_eq!(
        covered.len(),
        all.len(),
        "裁定表覆盖的字段数与契约实际字段数不符：裁定表 {} 个，契约 {all:?} 共 {} 个",
        covered.len(),
        all.len()
    );
}

#[test]
fn 受众属于身份层() {
    // docs/ui.md §4.3.3：受众是身份字段，属于 L0 恒定层。
    assert_eq!(
        ContractField::IdentityAudience.change_level(),
        ChangeLevel::L0Identity
    );
    assert_eq!(
        ContractField::IdentityAudience.asset_kind(),
        AssetKind::Identity
    );
}

#[test]
fn 字段路径表与裁定表逐字对应() {
    // 字段路径是提案与界面之间的契约。这里写字面量，
    // 不从实现里取值——否则改了实现，守卫也跟着改，永远绿。
    let 期望: &[(&str, ContractField)] = &[
        ("identity.display_name", ContractField::IdentityDisplayName),
        ("identity.positioning", ContractField::IdentityPositioning),
        ("identity.background", ContractField::IdentityBackground),
        ("identity.audience", ContractField::IdentityAudience),
        ("identity.redlines", ContractField::IdentityRedlines),
        ("tone.language", ContractField::ToneLanguage),
        ("tone.style", ContractField::ToneStyle),
        ("tone.preferences", ContractField::TonePreferences),
        ("tone.forbidden_phrases", ContractField::ToneForbiddenPhrases),
        ("tone.vocabulary", ContractField::ToneVocabulary),
        ("tone.output_format", ContractField::ToneOutputFormat),
        ("stance.traits", ContractField::StanceTraits),
        ("stance.temperament", ContractField::StanceTemperament),
        ("stance.values", ContractField::StanceValues),
        ("stance.principles", ContractField::StancePrinciples),
        ("stance.decision_rules", ContractField::StanceDecisionRules),
        ("stance.allowed_behaviors", ContractField::StanceAllowedBehaviors),
        ("stance.forbidden_behaviors", ContractField::StanceForbiddenBehaviors),
        ("stance.uncertainty_policy", ContractField::StanceUncertaintyPolicy),
        ("stance.safety_constraints", ContractField::StanceSafetyConstraints),
        ("taste.topics", ContractField::TasteTopics),
        ("taste.formats", ContractField::TasteFormats),
        ("taste.aesthetic", ContractField::TasteAesthetic),
        ("taste.preferred_models", ContractField::TastePreferredModels),
        ("taste.preferred_tools", ContractField::TastePreferredTools),
        ("taste.modality_preferences", ContractField::TasteModalityPreferences),
    ];

    for (路径, 字段) in 期望 {
        assert_eq!(
            ContractField::of_target(路径),
            Some(*字段),
            "{路径} 对应的字段不对"
        );
    }

    // 反过来也要齐：每个可治理字段都得有路径，
    // 否则界面上写不出来的字段就会被人提一条提不出等级的提案。
    for field in PersonaContract::all_fields() {
        assert!(
            期望.iter().any(|(_, f)| f == field),
            "{field:?} 没有对应的字段路径"
        );
    }
}

#[test]
fn 按等级可以筛出受该等级管辖的字段() {
    let l0 = PersonaContract::fields_at_level(ChangeLevel::L0Identity);
    assert!(!l0.is_empty());
    assert!(l0
        .iter()
        .all(|f| f.asset_kind() == AssetKind::Identity));

    let l4 = PersonaContract::fields_at_level(ChangeLevel::L4Capability);
    assert!(!l4.is_empty());
    assert!(l4
        .iter()
        .all(|f| f.asset_kind() == AssetKind::Taste));
}

#[test]
fn 变更等级可以回答是否允许自动发布() {
    // docs/kernel.md §2.1.2：L0、L1 禁止自动发布；L4 不走提案。
    assert!(!ChangeLevel::L0Identity.allows_auto_publish());
    assert!(!ChangeLevel::L1Stance.allows_auto_publish());
    assert!(ChangeLevel::L2Character.allows_auto_publish());
    assert!(ChangeLevel::L3Expression.allows_auto_publish());
    assert!(!ChangeLevel::L4Capability.requires_proposal());
}

#[test]
fn 发布必须覆盖全部四类资产() {
    let contract = 有效契约();
    let mut release = PersonaRelease::new_draft("rel-001", &contract).expect("创建草稿发布版本");
    release.items.retain(|i| i.asset_kind != AssetKind::Taste);

    let err = release.publish("human:owner", "eval-001").expect_err("缺资产不得发布");
    assert!(matches!(
        err,
        vp_domain::persona::ReleaseError::MissingAsset(AssetKind::Taste)
    ));
}

#[test]
fn 发布需要审批人与评测记录() {
    let contract = 有效契约();
    let mut release = PersonaRelease::new_draft("rel-001", &contract).expect("创建草稿发布版本");

    let err = release.publish("", "eval-001").expect_err("空审批人不得发布");
    assert!(matches!(err, vp_domain::persona::ReleaseError::EmptyApprover));

    let err = release.publish("human:owner", "").expect_err("空评测记录不得发布");
    assert!(matches!(err, vp_domain::persona::ReleaseError::EmptyEvaluation));
}

#[test]
fn 发布后保留回滚目标() {
    let contract = 有效契约();
    let mut release = PersonaRelease::new_draft("rel-002", &contract).expect("创建草稿发布版本");
    release.previous_release_id = Some("rel-001".into());

    release.publish("human:owner", "eval-001").expect("发布");

    assert_eq!(release.status, ReleaseStatus::Released);
    assert_eq!(
        release.rollback_target(),
        Some("rel-001"),
        "发布版本必须保留明确的回滚目标"
    );
    assert!(release.published_at.is_some());
}

#[test]
fn 草稿发布版本没有回滚目标() {
    let contract = 有效契约();
    let release = PersonaRelease::new_draft("rel-001", &contract).expect("创建草稿发布版本");
    assert_eq!(release.status, ReleaseStatus::Draft);
    assert_eq!(release.rollback_target(), None);
}

#[test]
fn 发布版本的四类资产校验和互不相同() {
    let contract = 有效契约();
    let release = PersonaRelease::new_draft("rel-001", &contract).expect("创建草稿发布版本");

    let checksums: std::collections::BTreeSet<&str> = release
        .items
        .iter()
        .map(|i| i.checksum.as_str())
        .collect();

    assert_eq!(
        checksums.len(),
        release.items.len(),
        "四类资产的校验和必须互不相同，否则无法定位是哪一类资产变了"
    );
}
