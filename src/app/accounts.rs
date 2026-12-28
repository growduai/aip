//! 平台账号凭据：明文保存在工作区 `config/accounts.json`，与模型密钥同一策略。
//! 凭据只通过环境变量注入能力进程，不进入任务目录、请求 JSON、回执和日志。
//! 平台集合与账号格式规则由能力清单声明，宿主不内置平台知识。
use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{AipError, Result};

pub const ENV_NAME: &str = "AIP_ACCOUNT";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub appid: String,
    pub secret: String,
    #[serde(default)]
    pub note: String,
    pub updated_at: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct AccountsFile {
    schema_version: u32,
    #[serde(default)]
    accounts: BTreeMap<String, BTreeMap<String, Account>>,
}

fn path(root: &Path) -> std::path::PathBuf {
    root.join("config").join("accounts.json")
}
fn load(root: &Path) -> Result<AccountsFile> {
    let path = path(root);
    if !path.exists() {
        return Ok(AccountsFile {
            schema_version: 1,
            ..Default::default()
        });
    }
    Ok(serde_json::from_slice(&std::fs::read(&path)?)?)
}
fn valid_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'))
}
/// 平台标识：小写字母、数字、-、_。允许哪些平台由能力清单声明。
fn valid_platform(p: &str) -> bool {
    !p.is_empty()
        && p.len() <= 40
        && p.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'))
}

/// 写入或覆盖一个账号。平台特有格式由能力声明校验，这里只做通用检查。
pub fn set(
    root: &Path,
    platform: &str,
    id: &str,
    appid: &str,
    secret: &str,
    note: &str,
) -> Result<()> {
    if !valid_platform(platform) || !valid_id(id) {
        return Err(AipError::Usage(
            "平台或账号 ID 无效（账号 ID 用小写字母、数字、-、_）".into(),
        ));
    }
    let appid = appid.trim();
    let secret = secret.trim();
    if appid.is_empty() || appid.len() > 256 || appid.contains('\0') {
        return Err(AipError::Usage("appid 无效".into()));
    }
    if secret.is_empty()
        || secret.len() > 128
        || !secret
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return Err(AipError::Usage("secret 无效".into()));
    }
    let mut file = load(root)?;
    file.schema_version = 1;
    file.accounts.entry(platform.into()).or_default().insert(
        id.into(),
        Account {
            appid: appid.into(),
            secret: secret.into(),
            note: note.trim().into(),
            updated_at: crate::ids::now_iso(),
        },
    );
    let path = path(root);
    std::fs::create_dir_all(path.parent().unwrap())?;
    std::fs::write(&path, serde_json::to_string_pretty(&file)? + "\n")?;
    Ok(())
}

/// 列表只返回元信息，绝不返回 secret。
pub fn list(root: &Path) -> Result<Vec<serde_json::Value>> {
    let file = load(root)?;
    Ok(file
        .accounts
        .iter()
        .flat_map(|(platform, items)| {
            items.iter().map(move |(id, a)| {
                serde_json::json!({"platform": platform, "id": id, "appid": a.appid, "note": a.note, "updated_at": a.updated_at})
            })
        })
        .collect())
}

pub fn credentials(root: &Path, platform: &str, id: &str) -> Result<Account> {
    if !valid_platform(platform) || !valid_id(id) {
        return Err(AipError::Usage("平台或账号 ID 无效".into()));
    }
    let file = load(root)?;
    file.accounts
        .get(platform)
        .and_then(|m| m.get(id))
        .cloned()
        .ok_or_else(|| {
            AipError::ConfigMissing(format!(
                "未配置 {platform} 账号 {id}：先运行 aip account set {platform} {id}"
            ))
        })
}

/// 注入给能力进程的环境变量。能力按 platform 与 account 匹配后使用。
pub fn env_for(platform: &str, id: &str, account: &Account) -> (String, String) {
    (
        ENV_NAME.into(),
        serde_json::json!({"platform": platform, "account": id, "appid": account.appid, "secret": account.secret}).to_string(),
    )
}

pub fn remove(root: &Path, platform: &str, id: &str) -> Result<()> {
    let mut file = load(root)?;
    let removed = file
        .accounts
        .get_mut(platform)
        .and_then(|m| m.remove(id))
        .is_some();
    if !removed {
        return Err(AipError::ConfigMissing(format!(
            "未配置 {platform} 账号 {id}"
        )));
    }
    std::fs::write(path(root), serde_json::to_string_pretty(&file)? + "\n")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_list_credentials_and_remove() {
        let dir = tempfile::tempdir().unwrap();
        assert!(set(dir.path(), "wechat", "main", "", "s", "").is_err());
        assert!(set(dir.path(), "WeChat", "main", "wx1", "s", "").is_err());
        set(
            dir.path(),
            "wechat",
            "main",
            "wx1234567890abcdef",
            "SECRET",
            "测试",
        )
        .unwrap();
        let listed = list(dir.path()).unwrap();
        assert_eq!(listed[0]["id"], "main");
        assert!(!listed[0].to_string().contains("SECRET"));
        let account = credentials(dir.path(), "wechat", "main").unwrap();
        assert_eq!(account.secret, "SECRET");
        let (name, value) = env_for("wechat", "main", &account);
        assert_eq!(name, "AIP_ACCOUNT");
        assert!(value.contains("SECRET") && value.contains("\"account\":\"main\""));
        assert!(credentials(dir.path(), "wechat", "other").is_err());
        remove(dir.path(), "wechat", "main").unwrap();
        assert!(remove(dir.path(), "wechat", "main").is_err());
    }
}
