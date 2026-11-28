//! 模型供应方配置、模型档案与能力配置的领域测试。
//!
//! 有一条硬要求特别值得盯住：**密钥不落库**。
//! `provider_configs` 只存系统钥匙串的引用，明文密钥混进 `config`
//! 会被挡下来——否则一次备份就把密钥带走了。

use vp_domain::settings::{
    CapabilityConfig, ModelProfile, ProviderConfig, ProviderKind, SettingsError,
};

fn 供应方() -> ProviderConfig {
    ProviderConfig::new("openai", "OpenAI", ProviderKind::Llm).expect("构造供应方配置")
}

#[test]
fn 供应方配置新建后默认可用() {
    let 配置 = 供应方();

    assert!(配置.enabled);
    assert_eq!(配置.provider_id, "openai");
    assert_eq!(配置.kind, ProviderKind::Llm);
    assert!(配置.api_key_ref.is_none(), "密钥引用默认没有");
}

#[test]
fn 供应方缺标识或显示名时被拒绝() {
    assert_eq!(
        ProviderConfig::new("", "显示名", ProviderKind::Llm).unwrap_err(),
        SettingsError::MissingId
    );
    assert_eq!(
        ProviderConfig::new("p-1", "  ", ProviderKind::Llm).unwrap_err(),
        SettingsError::MissingDisplayName
    );
}

#[test]
fn 配置里混进密钥明文时被拒绝() {
    let mut 配置 = 供应方();
    配置
        .config
        .insert("api_key".to_string(), "sk-明文密钥".to_string());

    assert_eq!(
        配置.校验().unwrap_err(),
        SettingsError::SecretInConfig("api_key".to_string())
    );
}

#[test]
fn 空值的密钥项不算混进明文() {
    let mut 配置 = 供应方();
    配置.config.insert("api_key".to_string(), "  ".to_string());

    assert!(配置.校验().is_ok(), "空的密钥项只是没填，不该被当成明文");
}

#[test]
fn 密钥引用本身是允许的() {
    let mut 配置 = 供应方();
    配置.api_key_ref = Some("keychain:openai".to_string());
    配置.config.insert("region".to_string(), "cn-north".to_string());

    assert!(配置.校验().is_ok());
}

#[test]
fn 本地供应方能认出来() {
    let mut 配置 = 供应方();
    assert!(!配置.是本地(), "默认不是本地");

    配置.config.insert("local".to_string(), "true".to_string());
    assert!(配置.是本地());
}

#[test]
fn 供应方可以停用再启用() {
    let mut 配置 = 供应方();
    配置.disable();
    assert!(!配置.enabled);
    配置.enable();
    assert!(配置.enabled);
}

#[test]
fn 供应方种类序列化是snake_case() {
    let 序列化 = serde_json::to_string(&ProviderKind::Embedding).expect("序列化");
    assert_eq!(序列化, "\"embedding\"");
}

#[test]
fn 模型档案新建后字段齐全() {
    let 档案 = ModelProfile::new("mp-1", "openai", "gpt-4o-mini").expect("构造模型档案");

    assert_eq!(档案.provider_id, "openai");
    assert_eq!(档案.model_id, "gpt-4o-mini");
    assert!(档案.temperature.is_none());
    assert!(档案.model_version.is_none());
}

#[test]
fn 模型档案缺项时被拒绝() {
    assert_eq!(
        ModelProfile::new("", "openai", "m").unwrap_err(),
        SettingsError::MissingId
    );
    assert_eq!(
        ModelProfile::new("mp-1", "  ", "m").unwrap_err(),
        SettingsError::MissingProviderId
    );
    assert_eq!(
        ModelProfile::new("mp-1", "openai", " ").unwrap_err(),
        SettingsError::MissingModelId
    );
}

#[test]
fn 温度超出范围时被拒绝() {
    let mut 档案 = ModelProfile::new("mp-1", "openai", "m").expect("构造模型档案");

    档案.temperature = Some(2.5);
    assert!(matches!(
        档案.校验().unwrap_err(),
        SettingsError::TemperatureOutOfRange(_)
    ));

    档案.temperature = Some(0.7);
    assert!(档案.校验().is_ok());
}

#[test]
fn 上下文窗口与超时不是正数时被拒绝() {
    let mut 档案 = ModelProfile::new("mp-1", "openai", "m").expect("构造模型档案");

    档案.context_window = Some(0);
    assert_eq!(
        档案.校验().unwrap_err(),
        SettingsError::ContextWindowInvalid(0)
    );

    档案.context_window = Some(128_000);
    档案.timeout_ms = Some(-1);
    assert_eq!(档案.校验().unwrap_err(), SettingsError::TimeoutInvalid(-1));

    档案.timeout_ms = Some(30_000);
    assert!(档案.校验().is_ok());
}

#[test]
fn 能力配置能读开关且默认是关() {
    let 配置 = CapabilityConfig::new("cc-1", "knowledge_verification").expect("构造能力配置");

    assert!(!配置.开关("l2_semantic"), "没配就是关");
    assert_eq!(配置.文本("备注"), None);
}

#[test]
fn 能力配置能设开关与文本() {
    let mut 配置 = CapabilityConfig::new("cc-1", "privacy").expect("构造能力配置");

    配置.设开关("allow_remote_calls", true);
    配置.设文本("note", "只在公司网络内用");

    assert!(配置.开关("allow_remote_calls"));
    assert!(!配置.开关("allow_memory_context"));
    assert_eq!(配置.文本("note"), Some("只在公司网络内用"));
}

#[test]
fn 能力配置缺能力名时被拒绝() {
    assert_eq!(
        CapabilityConfig::new("cc-1", "  ").unwrap_err(),
        SettingsError::MissingCapability
    );
    assert_eq!(
        CapabilityConfig::new("", "privacy").unwrap_err(),
        SettingsError::MissingId
    );
}
