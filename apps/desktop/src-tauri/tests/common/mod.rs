//! P3 桌面壳的测试夹具。
//!
//! 智能体运行时必须经人格运行时取人格上下文
//! （`docs/kernel.md` §4.2），所以夹具里要先发布一版人格，
//! 否则对话与创作都会因为「没有生效的人格版本」而失败。

#![allow(dead_code)]

use std::path::Path;
use std::sync::Arc;

use v_people_desktop_lib::persona::{publish_persona_of, save_persona_draft_of};
use v_people_desktop_lib::AppState;
use vp_domain::persona::{Identity, PersonaContract, Stance, Taste, Tone};
use vp_provider::{LocalEmbedding, MockProvider};

/// 把状态里的供应方与嵌入模型固定成本地的。
///
/// **测试不该被开发者本机的凭据文件带着跑**：真去调远程接口，
/// 余额不足就红，余额够就飘。各测试文件自建状态时也要过这一道。
pub fn 本地化(mut state: AppState) -> AppState {
    state.text_provider = Arc::new(MockProvider::new());
    state.embedding = Box::new(LocalEmbedding::new());
    state
}

/// 建一个带数字人与已发布人格的实例状态。
pub fn 状态(root: &Path) -> AppState {
    let state = AppState::open(root, "v-people").expect("初始化实例");
    // **强制用本地 mock。** 供应方与嵌入模型的选择都会读开发者本机的
    // 凭据文件，不覆盖的话，测试会真去调远程接口——余额不足就红，
    // 余额够就飘。测试要可复现，不能跟着本机的配置走。
    let state = 本地化(state);
    发布人格(&state);
    state
}

/// 建一个还没有发布任何人格的实例状态。
pub fn 无人格状态(root: &Path) -> AppState {
    本地化(AppState::open(root, "v-people").expect("初始化实例"))
}

/// 发布一版人格。
pub fn 发布人格(state: &AppState) {
    let draft = save_persona_draft_of(state, 契约(&state.instance.person_id)).expect("保存草稿");
    publish_persona_of(state, &draft.release_id, "human:owner", "eval-test").expect("发布人格");
}

/// 一份完整的人格契约。
pub fn 契约(person_id: &str) -> PersonaContract {
    PersonaContract {
        schema_version: "1.0".into(),
        person_id: person_id.into(),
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
