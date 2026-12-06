//! P3 编排服务的测试夹具。
//!
//! 这里刻意不写出 `rusqlite::Connection` 这个类型名：应用层不得直接
//! 依赖数据库驱动，类型由 `open_database` 推断。

#![allow(dead_code)]

use vp_domain::persona::{
    AssetKind, Identity, PersonaContract, PersonaRelease, Stance, Taste, Tone,
};
use vp_domain::ports::PersonaRepository;
use vp_storage::repository::SqlitePersonaRepository;

/// 把契约的四类资产都存到同一个版本上。
///
/// 多数用例要的是「四类资产齐了」，不是「四类各是第几版」；
/// 逐类版本化的用例自己调 `save_asset`。
pub fn 保存人格资产(
    repo: &SqlitePersonaRepository<'_>,
    contract: &PersonaContract,
    version: i64,
) {
    for kind in AssetKind::all() {
        repo.save_asset(&contract.person_id, kind, version, &contract.asset(kind))
            .expect("保存人格资产");
    }
}

/// 一份完整的人格契约。
pub fn 契约() -> PersonaContract {
    PersonaContract {
        schema_version: "1.0".into(),
        person_id: "v-people-growdu".into(),
        identity: Identity {
            display_name: "Growdu".into(),
            positioning: "技术型数字人".into(),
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
            topics: vec!["数据库内核".into()],
            formats: vec!["技术文章".into()],
            aesthetic: vec!["结构清晰".into()],
            preferred_models: vec!["claude-sonnet".into()],
            preferred_tools: vec!["ripgrep".into()],
            modality_preferences: Default::default(),
        },
    }
}

/// 建一份已发布的人格版本。
pub fn 已发布版本() -> PersonaRelease {
    let contract = 契约();
    let mut release = PersonaRelease::new_draft("rel-001", &contract).expect("创建草稿");
    release
        .publish("测试审核人", "eval-test")
        .expect("发布人格版本");
    assert!(
        release
            .items
            .iter()
            .any(|i| i.asset_kind == AssetKind::Identity),
        "发布版本要覆盖四类资产"
    );
    release
}
