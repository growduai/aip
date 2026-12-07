//! 桌面端设置命令的集成测试。
//!
//! 覆盖 `docs/ui.md` §4.8 的设置页：模型供应方、模型档案、
//! 能力配置与实例目录清单。
//!
//! 命令逻辑放在 `*_of(&AppState)` 里，可被直接调用：
//! Tauri 的 `State` 没有公开构造方式。

mod common;

use v_people_desktop_lib::settings::{
    get_capability_config_of, get_provider_config_of, list_capability_configs_of,
    list_instance_paths_of, list_model_profiles_of, list_provider_configs_of, local_model_select_of,
    local_model_save_endpoint_of, save_model_profile_of, save_provider_config_of,
    set_capability_switch_of,
};
use vp_domain::settings::{
    ModelProfile, ProviderConfig, ProviderKind, CAPABILITY_KNOWLEDGE_VERIFICATION, CAPABILITY_PRIVACY,
    SWITCH_ALLOW_REMOTE_CALLS, SWITCH_L0_DETERMINISTIC, SWITCH_L2_SEMANTIC,
};

fn 供应方() -> ProviderConfig {
    let mut provider =
        ProviderConfig::new("openai", "OpenAI", ProviderKind::Llm).expect("供应方参数应当合法");
    provider.endpoint = Some("https://api.openai.com/v1".to_string());
    provider.api_key_ref = Some("keychain:openai".to_string());
    provider
}

#[test]
fn 供应方配置能存能列() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    save_provider_config_of(&state, 供应方()).expect("保存供应方应当成功");

    let 列表 = list_provider_configs_of(&state).expect("列供应方应当成功");
    assert_eq!(列表.len(), 1);
    assert_eq!(列表[0].provider_id, "openai");
    assert_eq!(列表[0].api_key_ref.as_deref(), Some("keychain:openai"));
}

#[test]
fn 供应方详情只给非密信息() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    save_provider_config_of(&state, 供应方()).expect("保存供应方应当成功");

    let 详情 = get_provider_config_of(&state, "openai").expect("读供应方详情应当成功");
    assert_eq!(详情.provider_id, "openai");
    assert_eq!(详情.endpoint.as_deref(), Some("https://api.openai.com/v1"));
    // 密钥引用本身不出去，只说配了没有。
    assert!(详情.has_api_key_ref);
    let 序列化 = serde_json::to_string(&详情).expect("序列化应当成功");
    assert!(
        !序列化.contains("keychain:openai"),
        "密钥引用不该出现在返回给前端的内容里：{序列化}"
    );
}

#[test]
fn 读不存在的供应方详情会报错() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    assert!(get_provider_config_of(&state, "没有这个供应方").is_err());
}

#[test]
fn 供应方里混进密钥明文时保存被拒() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let mut provider = 供应方();
    provider
        .config
        .insert("api_key".to_string(), "sk-明文".to_string());

    assert!(
        save_provider_config_of(&state, provider).is_err(),
        "明文密钥不该被存下来"
    );
    assert!(list_provider_configs_of(&state).unwrap().is_empty());
}

#[test]
fn 模型档案能存能列并按供应方筛() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    save_provider_config_of(&state, 供应方()).expect("先有供应方");
    save_model_profile_of(
        &state,
        ModelProfile::new("mp-1", "openai", "gpt-4o-mini").expect("档案参数应当合法"),
    )
    .expect("保存档案应当成功");

    assert_eq!(list_model_profiles_of(&state, None).unwrap().len(), 1);
    assert_eq!(
        list_model_profiles_of(&state, Some("openai")).unwrap().len(),
        1
    );
    assert_eq!(
        list_model_profiles_of(&state, Some("别的供应方")).unwrap().len(),
        0
    );
}

#[test]
fn 能力配置能读能列() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let 配置 = get_capability_config_of(&state, CAPABILITY_KNOWLEDGE_VERIFICATION, None)
        .expect("读能力配置应当成功");
    assert_eq!(配置.capability, CAPABILITY_KNOWLEDGE_VERIFICATION);
    assert!(!配置.开关(SWITCH_L2_SEMANTIC), "L2 默认关");

    assert!(list_capability_configs_of(&state, None).unwrap().is_empty());
}

#[test]
fn 设开关后能读回来() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    set_capability_switch_of(
        &state,
        CAPABILITY_PRIVACY,
        None,
        SWITCH_ALLOW_REMOTE_CALLS,
        true,
    )
    .expect("设开关应当成功");

    let 配置 = get_capability_config_of(&state, CAPABILITY_PRIVACY, None).expect("读能力配置应当成功");
    assert!(配置.开关(SWITCH_ALLOW_REMOTE_CALLS));
    assert_eq!(list_capability_configs_of(&state, None).unwrap().len(), 1);
}

#[test]
fn 必开核验层关不掉() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let 结果 = set_capability_switch_of(
        &state,
        CAPABILITY_KNOWLEDGE_VERIFICATION,
        None,
        SWITCH_L0_DETERMINISTIC,
        false,
    );
    assert!(结果.is_err(), "L0 恒开，关不掉");
}

#[test]
fn 语义核验能显式打开() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    set_capability_switch_of(
        &state,
        CAPABILITY_KNOWLEDGE_VERIFICATION,
        None,
        SWITCH_L2_SEMANTIC,
        true,
    )
    .expect("打开 L2 应当成功");

    let 配置 = get_capability_config_of(&state, CAPABILITY_KNOWLEDGE_VERIFICATION, None)
        .expect("读能力配置应当成功");
    assert!(配置.开关(SWITCH_L2_SEMANTIC));
}

#[test]
fn 能力配置能挂在数字人上() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());
    let person_id = state.instance.person_id.clone();

    let 配置 = set_capability_switch_of(
        &state,
        CAPABILITY_PRIVACY,
        Some(person_id.as_str()),
        SWITCH_ALLOW_REMOTE_CALLS,
        true,
    )
    .expect("设开关应当成功");
    assert_eq!(配置.person_id.as_deref(), Some(person_id.as_str()));

    let 列表 = list_capability_configs_of(&state, Some(person_id.as_str())).unwrap();
    assert_eq!(列表.len(), 1);
}

#[test]
fn 实例目录清单齐活() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let 路径 = list_instance_paths_of(&state).expect("读目录清单应当成功");

    assert_eq!(路径.root, root.path().to_string_lossy());
    assert!(路径.database.ends_with("vpeople.sqlite"), "数据库位置：{}", 路径.database);
    assert!(路径.assets.ends_with("assets"), "资产目录：{}", 路径.assets);
    assert!(路径.models.ends_with("models"), "模型目录：{}", 路径.models);
    assert!(路径.logs.ends_with("logs"), "日志目录：{}", 路径.logs);
    assert!(路径.backups.ends_with("backups"), "备份目录：{}", 路径.backups);
}

#[test]
fn 选用本地模型存成本地供应方的档案() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());
    // 先配地址：档案挂在供应方名下，供应方得先在。
    local_model_save_endpoint_of(&state, "http://127.0.0.1:11434/v1")
        .expect("保存地址应当成功");

    let 档案 = local_model_select_of(&state, "qwen2.5:7b").expect("选用模型应当成功");

    // **档案归本地供应方**：归错了供应方，后端读档案时读不到。
    assert_eq!(档案.provider_id, "local-openai");
    assert_eq!(档案.model_id, "qwen2.5:7b");
    assert_eq!(档案.model_profile_id, "local-openai-qwen2.5:7b");

    let 列表 = list_model_profiles_of(&state, Some("local-openai")).expect("列档案应当成功");
    assert_eq!(列表.len(), 1, "档案存下来了：{列表:?}");
}

#[test]
fn 契约文件里的命令与注册的命令一一对应() {
    let raw = std::fs::read_to_string(contract_path()).expect("读取设置契约文件失败");
    let value: serde_json::Value = serde_json::from_str(&raw).expect("解析设置契约文件失败");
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

/// 壳里实际注册的设置命令。
const REGISTERED_COMMANDS: &[&str] = &[
    "list_provider_configs",
    "get_provider_config",
    "save_provider_config",
    "list_model_profiles",
    "save_model_profile",
    "list_capability_configs",
    "get_capability_config",
    "set_capability_switch",
    "list_instance_paths",
    "local_model_get_endpoint",
    "local_model_save_endpoint",
    "local_model_list",
    "local_model_status",
    "local_model_select",
];

fn contract_path() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../contract/settings.json")
}
