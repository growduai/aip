//! 设置命令层的集成测试。
//!
//! 覆盖 `get_provider_config`：返回给前端的只有非密信息——
//! 密钥引用本身不出去，只给「配了没有」（`docs/kernel.md` §11.2）。

use vp_application::commands::settings::设置命令;
use vp_domain::ports::SettingsRepository;
use vp_domain::settings::{ModelProfile, ProviderConfig, ProviderKind};
use vp_storage::repository::{OwnedMaintenanceRepository, OwnedSettingsRepository};
use vp_storage::sqlite::{apply_migrations, open_database};

/// 建好一个配置仓储。
fn 仓储() -> (tempfile::TempDir, OwnedSettingsRepository, OwnedMaintenanceRepository) {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let db_path = dir.path().join("vpeople.sqlite");
    {
        let conn = open_database(&db_path).expect("打开数据库");
        apply_migrations(&conn).expect("执行迁移");
    }
    let settings = OwnedSettingsRepository::open(&db_path).expect("打开配置仓储");
    let maintenance = OwnedMaintenanceRepository::new(dir.path());
    (dir, settings, maintenance)
}

/// 一个配了密钥引用的供应方。
fn 供应方() -> ProviderConfig {
    let mut provider =
        ProviderConfig::new("openai", "OpenAI", ProviderKind::Llm).expect("供应方参数应当合法");
    provider.endpoint = Some("https://api.openai.com/v1".to_string());
    provider.api_key_ref = Some("keychain:openai".to_string());
    provider
        .config
        .insert("region".to_string(), "cn-north".to_string());
    provider
}

#[test]
fn 供应方详情给出端点与启用状态() {
    let (_dir, settings, maintenance) = 仓储();
    let 命令 = 设置命令::new(&settings, &maintenance);
    命令.保存供应方(供应方()).expect("保存应当成功");

    let 详情 = 命令
        .供应方详情("openai")
        .expect("读详情应当成功");

    assert_eq!(详情.provider_id, "openai");
    assert_eq!(详情.display_name, "OpenAI");
    assert_eq!(详情.endpoint.as_deref(), Some("https://api.openai.com/v1"));
    assert!(详情.enabled);
    assert_eq!(详情.config.get("region").map(String::as_str), Some("cn-north"));
}

#[test]
fn 供应方详情只说配没配密钥不说引用本身() {
    let (_dir, settings, maintenance) = 仓储();
    let 命令 = 设置命令::new(&settings, &maintenance);
    命令.保存供应方(供应方()).expect("保存应当成功");

    let 详情 = 命令
        .供应方详情("openai")
        .expect("读详情应当成功");

    // 配了没有——这是个布尔。
    assert!(详情.has_api_key_ref);
    // 引用本身（钥匙串里那把钥匙叫什么）不在这张 DTO 里。
    // **认键名不认子串**：`has_api_key_ref` 里就带着 `api_key_ref`，
    // 全文搜会把自己也搜出来。
    let 序列化 = serde_json::to_value(&详情).expect("序列化应当成功");
    let 对象 = 序列化.as_object().expect("详情应当是个对象");
    assert!(对象.contains_key("has_api_key_ref"));
    assert!(!对象.contains_key("api_key_ref"));
    assert!(!序列化.to_string().contains("keychain:openai"));
}

#[test]
fn 没配密钥引用时说没配() {
    let (_dir, settings, maintenance) = 仓储();
    let 命令 = 设置命令::new(&settings, &maintenance);
    let mut provider = 供应方();
    provider.api_key_ref = None;
    命令.保存供应方(provider).expect("保存应当成功");

    let 详情 = 命令
        .供应方详情("openai")
        .expect("读详情应当成功");

    assert!(!详情.has_api_key_ref);
}

#[test]
fn 附加配置里像密钥的项被剔掉() {
    let (_dir, settings, maintenance) = 仓储();
    let 命令 = 设置命令::new(&settings, &maintenance);

    // 绕过校验直接写库：仓储层是可以被绕过的，
    // 详情这一道门得自己挡住明文密钥。
    let mut provider = 供应方();
    provider
        .config
        .insert("api_key".to_string(), "sk-明文".to_string());
    settings
        .save_provider(&provider)
        .expect("直接写库应当成功");

    let 详情 = 命令
        .供应方详情("openai")
        .expect("读详情应当成功");

    assert!(!详情.config.contains_key("api_key"));
    let 序列化 = serde_json::to_string(&详情).expect("序列化应当成功");
    assert!(!序列化.contains("sk-明文"));
}

#[test]
fn 供应方详情带上这个供应方名下的模型() {
    let (_dir, settings, maintenance) = 仓储();
    let 命令 = 设置命令::new(&settings, &maintenance);
    命令.保存供应方(供应方()).expect("保存应当成功");
    设置命令::new(&settings, &maintenance)
        .保存模型档案(
            ModelProfile::new("mp-1", "openai", "gpt-4o-mini").expect("档案参数应当合法"),
        )
        .expect("保存档案应当成功");

    let 详情 = 命令
        .供应方详情("openai")
        .expect("读详情应当成功");

    assert_eq!(详情.model_ids, vec!["gpt-4o-mini".to_string()]);
}

#[test]
fn 读不存在的供应方会报错() {
    let (_dir, settings, maintenance) = 仓储();
    let 命令 = 设置命令::new(&settings, &maintenance);

    let 结局 = 命令.供应方详情("没有这个供应方");

    assert!(结局.is_err());
    assert!(结局.unwrap_err().contains("找不到供应方配置"));
}
