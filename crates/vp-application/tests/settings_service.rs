//! 设置服务的集成测试。
//!
//! 覆盖 `docs/ui.md` §4.8 的设置页与 `docs/kernel.md` §2.7.4 的核验分层：
//! 这一层把「用户配了什么」变成「系统怎么用」。
//!
//! 两条硬规则守在这一层：
//! - L0 与 L1 恒开不可关
//! - L2 语义核验默认关闭
//!
//! 应用层只经由仓储接口访问数据，不直接依赖数据库驱动
//! （`docs/kernel.md` §8.1 约束 5）。

use vp_application::services::settings::{SettingsService, SettingsServiceError};
use vp_domain::ports::PersonRepository;
use vp_domain::settings::{
    CapabilityConfig, ModelProfile, ProviderConfig, ProviderKind, SettingsError,
    CAPABILITY_KNOWLEDGE_VERIFICATION, CAPABILITY_PRIVACY, SWITCH_ALLOW_MEMORY_CONTEXT,
    SWITCH_ALLOW_REMOTE_CALLS, SWITCH_L0_DETERMINISTIC, SWITCH_L1_STRUCTURAL, SWITCH_L2_SEMANTIC,
};
use vp_storage::repository::OwnedSettingsRepository;
use vp_storage::sqlite::{apply_migrations, open_database};

fn 仓储() -> (tempfile::TempDir, std::path::PathBuf, OwnedSettingsRepository) {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let db_path = dir.path().join("vpeople.sqlite");
    {
        let conn = open_database(&db_path).expect("打开数据库");
        apply_migrations(&conn).expect("执行迁移");
    }
    let repo = OwnedSettingsRepository::open(&db_path).expect("打开配置仓储");
    (dir, db_path, repo)
}

/// 能力配置挂在数字人上，得先有这个数字人（外键）。
fn 建数字人(db_path: &std::path::Path) {
    let conn = open_database(db_path).expect("打开数据库");
    let 现在 = chrono::Utc::now();
    vp_storage::repository::SqlitePersonRepository::new(&conn)
        .upsert_person(&vp_domain::ports::VPerson {
            person_id: "v-people-growdu".into(),
            display_name: "Growdu".into(),
            positioning: "技术型数字人".into(),
            instance_id: "inst-001".into(),
            created_at: 现在,
            updated_at: 现在,
        })
        .expect("建数字人应当成功");
}

#[test]
fn 存进去的供应方能列出来() {
    let (_dir, _db, repo) = 仓储();
    let 服务 = SettingsService::new(&repo);

    let mut provider =
        ProviderConfig::new("openai", "OpenAI", ProviderKind::Llm).expect("供应方参数应当合法");
    provider.endpoint = Some("https://api.openai.com/v1".to_string());
    服务.保存供应方(provider.clone()).expect("保存应当成功");

    let 列表 = 服务.供应方列表().expect("列供应方应当成功");
    assert_eq!(列表.len(), 1);
    assert_eq!(列表[0], provider);
}

#[test]
fn 供应方里混进密钥明文时保存被拒() {
    let (_dir, _db, repo) = 仓储();
    let 服务 = SettingsService::new(&repo);

    let mut provider =
        ProviderConfig::new("openai", "OpenAI", ProviderKind::Llm).expect("供应方参数应当合法");
    provider
        .config
        .insert("api_key".to_string(), "sk-明文".to_string());

    let 结果 = 服务.保存供应方(provider);
    assert!(matches!(结果, Err(SettingsServiceError::Invalid(SettingsError::SecretInConfig(_)))));
    assert!(
        服务.供应方列表().unwrap().is_empty(),
        "没保存成功就不该出现在列表里"
    );
}

#[test]
fn 模型档案保存前过校验() {
    let (_dir, _db, repo) = 仓储();
    let 服务 = SettingsService::new(&repo);

    // 档案挂在供应方上，外键对着 provider_configs 走。
    服务
        .保存供应方(ProviderConfig::new("openai", "OpenAI", ProviderKind::Llm).unwrap())
        .expect("先有供应方");

    let mut 档案 = ModelProfile::new("mp-1", "openai", "gpt-4o-mini").expect("档案参数应当合法");
    档案.temperature = Some(9.0);

    let 结果 = 服务.保存模型档案(档案.clone());
    assert!(matches!(
        结果,
        Err(SettingsServiceError::Invalid(SettingsError::TemperatureOutOfRange(_)))
    ));

    档案.temperature = Some(0.7);
    服务.保存模型档案(档案).expect("合法档案应当保存成功");
    assert_eq!(服务.模型档案列表(None).unwrap().len(), 1);
}

#[test]
fn 核验开关默认是语义层关() {
    let (_dir, _db, repo) = 仓储();
    let 服务 = SettingsService::new(&repo);

    let 配置 = 服务.能力配置(CAPABILITY_KNOWLEDGE_VERIFICATION, None).expect("读能力配置应当成功");
    assert!(!配置.开关(SWITCH_L2_SEMANTIC), "L2 默认关");
}

#[test]
fn 语义核验可以显式打开() {
    let (_dir, _db, repo) = 仓储();
    let 服务 = SettingsService::new(&repo);

    let 配置 = 服务
        .设开关(CAPABILITY_KNOWLEDGE_VERIFICATION, None, SWITCH_L2_SEMANTIC, true)
        .expect("打开 L2 应当成功");
    assert!(配置.开关(SWITCH_L2_SEMANTIC));

    let 读回 = 服务
        .能力配置(CAPABILITY_KNOWLEDGE_VERIFICATION, None)
        .expect("读能力配置应当成功");
    assert!(读回.开关(SWITCH_L2_SEMANTIC), "开关要落库");
}

#[test]
fn 必开核验层关不掉() {
    let (_dir, _db, repo) = 仓储();
    let 服务 = SettingsService::new(&repo);

    for 键 in [SWITCH_L0_DETERMINISTIC, SWITCH_L1_STRUCTURAL] {
        let 结果 = 服务.设开关(CAPABILITY_KNOWLEDGE_VERIFICATION, None, 键, false);
        assert!(
            matches!(结果, Err(SettingsServiceError::LayerLocked(_))),
            "必开层「{键}」不该被关掉"
        );
    }
}

#[test]
fn 隐私开关能读写() {
    let (_dir, _db, repo) = 仓储();
    let 服务 = SettingsService::new(&repo);

    let 配置 = 服务
        .设开关(CAPABILITY_PRIVACY, None, SWITCH_ALLOW_REMOTE_CALLS, true)
        .expect("设隐私开关应当成功");
    assert!(配置.开关(SWITCH_ALLOW_REMOTE_CALLS));
    assert!(
        !配置.开关(SWITCH_ALLOW_MEMORY_CONTEXT),
        "没开的开关默认就是关"
    );

    let 读回 = 服务.能力配置(CAPABILITY_PRIVACY, None).expect("读能力配置应当成功");
    assert!(读回.开关(SWITCH_ALLOW_REMOTE_CALLS));
}

#[test]
fn 能力配置没有时现建一份默认的() {
    let (_dir, _db, repo) = 仓储();
    let 服务 = SettingsService::new(&repo);

    let 配置 = 服务.能力配置(CAPABILITY_PRIVACY, None).expect("读能力配置应当成功");
    assert_eq!(配置.capability, CAPABILITY_PRIVACY);
    assert!(配置.person_id.is_none(), "没指定数字人就是全局的");
    assert!(配置.config.is_empty());
    assert!(
        服务.能力配置列表(None).unwrap().is_empty(),
        "只读不写就不该落库"
    );
}

#[test]
fn 能力配置能挂在数字人上() {
    let (_dir, db, repo) = 仓储();
    建数字人(&db);
    let 服务 = SettingsService::new(&repo);

    let 配置 = 服务
        .设开关(CAPABILITY_PRIVACY, Some("v-people-growdu"), SWITCH_ALLOW_REMOTE_CALLS, true)
        .expect("设开关应当成功");
    assert_eq!(配置.person_id.as_deref(), Some("v-people-growdu"));
    assert!(配置
        .capability_config_id
        .contains("v-people-growdu"));
}

#[test]
fn 手工存的能力配置也能读出来() {
    let (_dir, _db, repo) = 仓储();
    let 服务 = SettingsService::new(&repo);

    let mut 配置 = CapabilityConfig::new("cc-1", CAPABILITY_PRIVACY).expect("能力配置参数应当合法");
    配置.设开关(SWITCH_ALLOW_REMOTE_CALLS, true);
    服务.保存能力配置(配置).expect("保存应当成功");

    let 列表 = 服务.能力配置列表(None).expect("列能力配置应当成功");
    assert_eq!(列表.len(), 1);
    assert!(列表[0].开关(SWITCH_ALLOW_REMOTE_CALLS));
}
