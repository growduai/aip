//! 模型供应方、模型档案与能力配置仓储的集成测试。
//!
//! 这一组配置决定「用什么模型、在哪儿跑、能做什么」，
//! 存取必须一个字段都不丢——尤其 config 那张键值表。

use vp_domain::ports::{PersonRepository, SettingsRepository, VPerson};
use vp_domain::settings::{CapabilityConfig, ModelProfile, ProviderConfig, ProviderKind};
use vp_storage::repository::{SqlitePersonRepository, SqliteSettingsRepository};
use vp_storage::sqlite::{apply_migrations, open_database};

fn 数据库() -> (tempfile::TempDir, rusqlite::Connection) {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let conn = open_database(&dir.path().join("vpeople.sqlite")).expect("打开数据库");
    apply_migrations(&conn).expect("执行迁移");
    (dir, conn)
}

/// 能力配置挂在数字人上，得先有这个数字人（外键）。
fn 建数字人(conn: &rusqlite::Connection) {
    let 现在 = chrono::Utc::now();
    SqlitePersonRepository::new(conn)
        .upsert_person(&VPerson {
            person_id: "v-people-growdu".into(),
            display_name: "Growdu".into(),
            positioning: "技术型数字人".into(),
            instance_id: "inst-001".into(),
            created_at: 现在,
            updated_at: 现在,
        })
        .expect("建数字人应当成功");
}

fn 供应方() -> ProviderConfig {
    let mut provider = ProviderConfig::new("openai", "OpenAI", ProviderKind::Llm).expect("供应方参数应当合法");
    provider.endpoint = Some("https://api.openai.com/v1".to_string());
    provider.api_key_ref = Some("keychain:openai".to_string());
    provider.config.insert("region".to_string(), "cn-north".to_string());
    provider
}

#[test]
fn 供应方配置可以存取() {
    let (_dir, conn) = 数据库();
    let repo = SqliteSettingsRepository::new(&conn);

    let provider = 供应方();
    repo.save_provider(&provider).expect("保存供应方应当成功");

    let 读回 = repo
        .load_provider("openai")
        .expect("读取应当成功")
        .expect("供应方应当还在");
    assert_eq!(读回, provider, "存取一趟一个字段都不能丢");
}

#[test]
fn 供应方配置里的键值原样回来() {
    let (_dir, conn) = 数据库();
    let repo = SqliteSettingsRepository::new(&conn);

    let mut provider = 供应方();
    provider
        .config
        .insert("中文键".to_string(), "值里有 \"引号\" 与逗号,号".to_string());
    provider.config.insert("local".to_string(), "true".to_string());
    repo.save_provider(&provider).expect("保存供应方应当成功");

    let 读回 = repo.load_provider("openai").unwrap().unwrap();
    assert_eq!(
        读回.config.get("中文键").map(String::as_str),
        Some("值里有 \"引号\" 与逗号,号")
    );
    assert!(读回.是本地());
}

#[test]
fn 重复保存供应方是覆盖() {
    let (_dir, conn) = 数据库();
    let repo = SqliteSettingsRepository::new(&conn);

    let mut provider = 供应方();
    repo.save_provider(&provider).expect("保存应当成功");

    provider.display_name = "OpenAI 新版".to_string();
    provider.disable();
    repo.save_provider(&provider).expect("覆盖保存应当成功");

    let 读回 = repo.load_provider("openai").unwrap().unwrap();
    assert_eq!(读回.display_name, "OpenAI 新版");
    assert!(!读回.enabled);
    assert_eq!(repo.list_providers().unwrap().len(), 1, "覆盖不是新增");
}

#[test]
fn 不存在的供应方读回是空() {
    let (_dir, conn) = 数据库();
    let repo = SqliteSettingsRepository::new(&conn);

    assert!(repo.load_provider("不存在的").unwrap().is_none());
}

#[test]
fn 供应方能全部列出来() {
    let (_dir, conn) = 数据库();
    let repo = SqliteSettingsRepository::new(&conn);

    repo.save_provider(&供应方()).expect("保存应当成功");
    let mut 本地 = ProviderConfig::new("ollama", "本机推理", ProviderKind::Llm).unwrap();
    本地.config.insert("local".to_string(), "true".to_string());
    repo.save_provider(&本地).expect("保存应当成功");

    let 列表 = repo.list_providers().expect("列出供应方应当成功");
    assert_eq!(列表.len(), 2);
    assert!(列表.iter().any(|项| 项.provider_id == "openai"));
    assert!(列表.iter().any(|项| 项.是本地()));
}

#[test]
fn 模型档案可以存取() {
    let (_dir, conn) = 数据库();
    let repo = SqliteSettingsRepository::new(&conn);
    repo.save_provider(&供应方()).expect("先有供应方");

    let mut 档案 = ModelProfile::new("mp-1", "openai", "gpt-4o-mini").expect("档案参数应当合法");
    档案.model_version = Some("2024-07-18".to_string());
    档案.temperature = Some(0.7);
    档案.context_window = Some(128_000);
    档案.timeout_ms = Some(30_000);
    repo.save_model_profile(&档案).expect("保存档案应当成功");

    let 读回 = repo
        .load_model_profile("mp-1")
        .unwrap()
        .expect("档案应当还在");
    assert_eq!(读回, 档案);
}

#[test]
fn 模型档案能按供应方筛选() {
    let (_dir, conn) = 数据库();
    let repo = SqliteSettingsRepository::new(&conn);
    repo.save_provider(&供应方()).expect("先有供应方");

    let mut 本地 = ProviderConfig::new("ollama", "本机推理", ProviderKind::Llm).unwrap();
    本地.config.insert("local".to_string(), "true".to_string());
    repo.save_provider(&本地).expect("先有第二个供应方");

    repo.save_model_profile(&ModelProfile::new("mp-1", "openai", "gpt-4o-mini").unwrap())
        .expect("保存应当成功");
    repo.save_model_profile(&ModelProfile::new("mp-2", "ollama", "qwen2.5").unwrap())
        .expect("保存应当成功");

    assert_eq!(repo.list_model_profiles(None).unwrap().len(), 2);
    let 只看本机 = repo.list_model_profiles(Some("ollama")).unwrap();
    assert_eq!(只看本机.len(), 1);
    assert_eq!(只看本机[0].model_id, "qwen2.5");
}

#[test]
fn 能力配置可以存取() {
    let (_dir, conn) = 数据库();
    let repo = SqliteSettingsRepository::new(&conn);

    let mut 配置 = CapabilityConfig::new("cc-1", "knowledge_verification").expect("能力配置应当合法");
    配置.设开关("l2_semantic", true);
    配置.设文本("note", "只在公司网络内用");
    repo.save_capability_config(&配置).expect("保存能力配置应当成功");

    let 读回 = repo
        .load_capability_config("cc-1")
        .unwrap()
        .expect("能力配置应当还在");
    assert_eq!(读回, 配置);
    assert!(读回.开关("l2_semantic"));
}

#[test]
fn 能力配置能按数字人筛选() {
    let (_dir, conn) = 数据库();
    建数字人(&conn);
    let repo = SqliteSettingsRepository::new(&conn);

    let mut 全局 = CapabilityConfig::new("cc-global", "privacy").unwrap();
    全局.person_id = None;
    repo.save_capability_config(&全局).expect("保存应当成功");

    let mut 专属 = CapabilityConfig::new("cc-person", "privacy").unwrap();
    专属.person_id = Some("v-people-growdu".to_string());
    repo.save_capability_config(&专属).expect("保存应当成功");

    assert_eq!(repo.list_capability_configs(None).unwrap().len(), 2);
    let 只看这个人的 = repo
        .list_capability_configs(Some("v-people-growdu"))
        .unwrap();
    assert_eq!(只看这个人的.len(), 1);
    assert_eq!(只看这个人的[0].capability_config_id, "cc-person");
}

#[test]
fn 空配置也能存取() {
    let (_dir, conn) = 数据库();
    let repo = SqliteSettingsRepository::new(&conn);

    let provider = ProviderConfig::new("local-mock", "本机 mock", ProviderKind::Llm).unwrap();
    repo.save_provider(&provider).expect("保存应当成功");

    let 读回 = repo.load_provider("local-mock").unwrap().unwrap();
    assert!(读回.config.is_empty());
    assert_eq!(读回, provider);
}
