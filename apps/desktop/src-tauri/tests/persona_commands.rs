//! 桌面端人格命令的集成测试。
//!
//! 命令逻辑放在 `*_of(&AppState)` 里，可被直接调用：
//! Tauri 的 `State` 没有公开构造方式。

use v_people_desktop_lib::persona::{
    compare_persona_versions_of, get_persona_of, list_persona_versions_of, publish_persona_of,
    rollback_persona_of, save_persona_draft_of,
};
mod common;

use v_people_desktop_lib::AppState;
use vp_domain::persona::{AssetKind, Identity, PersonaContract, Stance, Taste, Tone};

fn 状态(root: &std::path::Path) -> AppState {
    // 测试固定用本地供应方：真去调远程接口，余额不足就红，余额够就飘。
    common::本地化(AppState::open(root, "v-people").expect("初始化实例"))
}

fn 契约(person_id: &str) -> PersonaContract {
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

#[test]
fn 没有发布时人格为空但结构完整() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let detail = get_persona_of(&state).expect("读取人格");

    assert!(detail.release_id.is_none(), "还没有发布任何版本");
    assert_eq!(detail.contract.person_id, state.instance.person_id);
    assert!(detail.redlines.is_empty());
}

#[test]
fn 保存草稿后可列出草稿且不影响生效版本() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    save_persona_draft_of(&state, 契约(&state.instance.person_id)).expect("保存草稿");

    let versions = list_persona_versions_of(&state).expect("列出版本");
    assert_eq!(versions.len(), 1);
    assert_eq!(versions[0].status, vp_domain::persona::ReleaseStatus::Draft);

    let detail = get_persona_of(&state).expect("读取人格");
    assert!(
        detail.active_release_id.is_none(),
        "草稿不得成为生效版本"
    );
    // 正在编辑的那一版是草稿：草稿里的改动看不见等于没保存。
    assert_eq!(
        detail.release_id.as_deref(),
        Some(versions[0].release_id.as_str()),
        "详情要指出正在编辑的是哪一版"
    );
    assert_eq!(detail.status, Some(vp_domain::persona::ReleaseStatus::Draft));
    // 四类资产各自的版本号要报给界面。
    assert_eq!(
        detail.asset_versions.get(&AssetKind::Identity),
        Some(&1),
        "四类资产各自的版本号要报给界面"
    );
    assert_eq!(detail.asset_versions.get(&AssetKind::Taste), Some(&1));
}

#[test]
fn 发布后人格详情包含契约与版本() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let draft = save_persona_draft_of(&state, 契约(&state.instance.person_id)).expect("保存草稿");
    publish_persona_of(&state, &draft.release_id, "human:owner", "eval-001").expect("发布");

    let detail = get_persona_of(&state).expect("读取人格");
    assert_eq!(detail.release_id.as_deref(), Some(draft.release_id.as_str()));
    assert_eq!(detail.contract.identity.display_name, "Growdu");
    assert_eq!(detail.redlines, vec!["不编造技术事实".to_string()]);
    assert!(detail.anchor.is_some(), "发布后应当有锚点快照");
}

#[test]
fn 回滚目标指向上一生效版本() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let first = save_persona_draft_of(&state, 契约(&state.instance.person_id)).expect("保存第一个草稿");
    publish_persona_of(&state, &first.release_id, "human:owner", "eval-001").expect("发布第一个版本");

    let mut 第二份 = 契约(&state.instance.person_id);
    第二份.taste.topics.push("分布式系统".into());
    let second = save_persona_draft_of(&state, 第二份).expect("保存第二个草稿");
    publish_persona_of(&state, &second.release_id, "human:owner", "eval-002").expect("发布第二个版本");

    let detail = get_persona_of(&state).expect("读取人格");
    assert_eq!(detail.release_id.as_deref(), Some(second.release_id.as_str()));
    assert_eq!(
        detail.previous_release_id.as_deref(),
        Some(first.release_id.as_str()),
        "回滚目标要是上一生效版本，不是当前版本"
    );
}

#[test]
fn 只发布过一版时没有回滚目标() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let draft = save_persona_draft_of(&state, 契约(&state.instance.person_id)).expect("保存草稿");
    publish_persona_of(&state, &draft.release_id, "human:owner", "eval-001").expect("发布");

    let detail = get_persona_of(&state).expect("读取人格");
    assert_eq!(
        detail.previous_release_id, None,
        "第一版没有上一版可回滚，不能编一个出来"
    );
}

#[test]
fn 回滚后当前生效版本改变且历史保留() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let first = save_persona_draft_of(&state, 契约(&state.instance.person_id)).expect("保存第一个草稿");
    publish_persona_of(&state, &first.release_id, "human:owner", "eval-001").expect("发布第一个版本");

    let mut 第二份 = 契约(&state.instance.person_id);
    第二份.taste.topics.push("分布式系统".into());
    let second = save_persona_draft_of(&state, 第二份).expect("保存第二个草稿");
    publish_persona_of(&state, &second.release_id, "human:owner", "eval-002").expect("发布第二个版本");

    let rolled = rollback_persona_of(&state, &first.release_id, "human:owner", "eval-003").expect("回滚");

    let detail = get_persona_of(&state).expect("读取人格");
    assert_eq!(detail.release_id.as_deref(), Some(rolled.release_id.as_str()));
    assert_eq!(detail.contract.taste.topics, vec!["数据库内核".to_string()]);

    let versions = list_persona_versions_of(&state).expect("列出版本");
    assert!(
        versions.len() >= 3,
        "回滚不得抹掉历史版本，实测 {} 个",
        versions.len()
    );
}

#[test]
fn 版本比较返回变化字段() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let first = save_persona_draft_of(&state, 契约(&state.instance.person_id)).expect("保存第一个草稿");
    publish_persona_of(&state, &first.release_id, "human:owner", "eval-001").expect("发布第一个版本");

    let mut 第二份 = 契约(&state.instance.person_id);
    第二份.taste.topics.push("分布式系统".into());
    let second = save_persona_draft_of(&state, 第二份).expect("保存第二个草稿");
    publish_persona_of(&state, &second.release_id, "human:owner", "eval-002").expect("发布第二个版本");

    let changes = compare_persona_versions_of(&state, &first.release_id, &second.release_id)
        .expect("比较版本");

    assert!(changes.iter().any(|change| {
        change.field == vp_domain::persona::ContractField::TasteTopics
    }));
}

#[test]
fn 保存草稿不会覆盖已发布的版本() {
    // 草稿与已发布版本必须各占各的：保存草稿不能把发布过的历史抹掉。
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let first = save_persona_draft_of(&state, 契约(&state.instance.person_id)).expect("保存第一个草稿");
    publish_persona_of(&state, &first.release_id, "human:owner", "eval-001").expect("发布第一个版本");

    let mut 第二份 = 契约(&state.instance.person_id);
    第二份.tone.style = vec!["更口语化".into()];
    save_persona_draft_of(&state, 第二份).expect("保存第二个草稿");

    let versions = list_persona_versions_of(&state).expect("列出版本");
    assert!(
        versions.len() >= 2,
        "保存草稿后应当同时有已发布版本与草稿，实测 {} 个",
        versions.len()
    );

    let published = versions
        .iter()
        .find(|v| v.status == vp_domain::persona::ReleaseStatus::Released)
        .expect("已发布版本必须还在");
    assert_eq!(published.release_id, first.release_id);
}

#[test]
fn 连续保存草稿复用同一个草稿版本() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let first = save_persona_draft_of(&state, 契约(&state.instance.person_id)).expect("保存草稿");
    let second = save_persona_draft_of(&state, 契约(&state.instance.person_id)).expect("再次保存草稿");

    assert_eq!(
        first.release_id, second.release_id,
        "未发布的草稿应当被复用，而不是每次新建一个"
    );

    let versions = list_persona_versions_of(&state).expect("列出版本");
    assert_eq!(versions.len(), 1);
}

/// 壳里实际注册的人格命令。
///
/// 契约文件 `apps/desktop/contract/persona.json` 里的命令名必须落在这个集合内，
/// 且这个集合里的每个命令都要写进契约文件——两边对不齐，前端就会调不到。
const REGISTERED_COMMANDS: &[&str] = &[
    "get_persona",
    "list_persona_versions",
    "save_persona_draft",
    "publish_persona",
    "rollback_persona",
    "compare_persona_versions",
];

fn contract_path() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../contract/persona.json")
}

#[test]
fn 契约文件里的命令与注册的命令一一对应() {
    let raw = std::fs::read_to_string(contract_path()).expect("读取人格契约文件失败");
    let value: serde_json::Value = serde_json::from_str(&raw).expect("解析人格契约文件失败");
    let commands = value["commands"].as_object().expect("契约里必须有 commands");

    for (key, name) in commands {
        let name = name.as_str().expect("命令名必须是字符串");
        assert!(
            REGISTERED_COMMANDS.contains(&name),
            "契约里的 {key} 指向未注册的命令 {name}"
        );
    }

    for name in REGISTERED_COMMANDS {
        assert!(
            commands.values().any(|value| value.as_str() == Some(*name)),
            "已注册的命令 {name} 没有写进契约文件"
        );
    }
}

#[test]
fn 人格契约的字段名与权威示例一致() {
    // docs/kernel.md §2.1.1 的契约示例用 snake_case 字段名。
    // 前端按同一套名字解析，两边不能各写一套。
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let draft = save_persona_draft_of(&state, 契约(&state.instance.person_id)).expect("保存草稿");
    let detail = get_persona_of(&state).expect("读取人格");
    let _ = draft;

    let value = serde_json::to_value(&detail.contract).expect("序列化契约");
    let object = value.as_object().expect("契约是对象");

    for key in ["schema_version", "person_id", "identity", "tone", "stance", "taste"] {
        assert!(object.contains_key(key), "契约缺少字段 {key}");
    }

    let identity = object["identity"].as_object().expect("身份是对象");
    for key in ["display_name", "positioning", "redlines"] {
        assert!(identity.contains_key(key), "身份缺少字段 {key}");
    }
}
