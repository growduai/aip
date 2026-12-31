//! Unified view over existing chat profiles and workspace media configuration.
use super::{media, model};
use crate::{
    config::{MediaProviderConfig, ModelProfile, ModelsConfig},
    error::{AipError, Result},
};
use serde_json::{json, Value};
use sqlx::SqlitePool;
use std::{path::Path, time::Duration};

pub fn invalid(s: &str) -> AipError {
    AipError::Usage(s.into())
}
fn media_rows(root: &Path) -> Result<Vec<MediaProviderConfig>> {
    let path = root.join("config/models.json");
    if !path.try_exists()? {
        return Ok(vec![]);
    }
    Ok(serde_json::from_slice::<ModelsConfig>(&std::fs::read(path)?)?.media_providers)
}
// Only share credentials with the exact service origin configured for chat.
// A model name or a compatible proxy alone does not imply media support.
fn shared_media(profile: &ModelProfile) -> Option<MediaProviderConfig> {
    if profile.provider != "openai-compatible"
        || profile.id == "local"
        || profile.api_key.as_deref().is_none_or(|k| {
            k.is_empty()
                || (k.starts_with("keychain:")
                    && !(k == "keychain:MINIMAX_API_KEY"
                        && matches!(
                            profile.endpoint.as_deref(),
                            Some("https://api.minimaxi.com/v1" | "https://api.minimax.cn/v1")
                        )))
        })
    {
        return None;
    }
    let url = profile.endpoint.as_deref()?.trim_end_matches('/');
    let base = url.strip_suffix("/v1").unwrap_or(url);
    if !matches!(
        base,
        "https://api.minimaxi.com"
            | "https://api.minimax.io"
            | "https://api.minimax.chat"
            | "https://api.minimax.cn"
    ) {
        return None;
    }
    Some(MediaProviderConfig {
        id: profile.id.clone(),
        provider: "minimax".into(),
        endpoint: base.into(),
        api_key: None,
        models: json!({"tts":"speech-2.8-hd","image":"image-01","video":"MiniMax-Hailuo-02"}),
        scope: None,
        command: None,
    })
}

pub async fn media_config(pool: &SqlitePool, root: &Path, id: &str) -> Result<MediaProviderConfig> {
    if let Some(cfg) = media_rows(root)?.into_iter().find(|p| p.id == id) {
        return Ok(cfg);
    }
    let profile = model::get(pool, id).await?;
    let mut cfg = shared_media(&profile)
        .ok_or_else(|| AipError::ConfigMissing(format!("媒体供应商未配置：{id}")))?;
    cfg.api_key = crate::adapters::model::credential(&profile)?;
    Ok(cfg)
}

pub async fn media_options(pool: &SqlitePool, root: &Path) -> Result<Vec<Value>> {
    let mut rows: Vec<_> = list(pool, root)
        .await?
        .into_iter()
        .filter(|r| r["kind"] == "media")
        .collect();
    for c in model::list(pool).await?.iter().filter_map(shared_media) {
        if !rows.iter().any(|r| r["id"] == c.id) {
            rows.push(json!({"id":c.id,"kind":"media","provider":c.provider,"models":c.models,"external":false,"issues":[],"shared":true}));
        }
    }
    Ok(rows)
}

pub fn executable(name: &str) -> bool {
    fn check(p: &Path) -> bool {
        if !p.is_file() {
            return false;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            p.metadata()
                .is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
        }
        #[cfg(not(unix))]
        {
            true
        }
    }
    if name.contains('/') {
        return check(Path::new(name));
    }
    std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .any(|p| check(&p.join(name)))
}
fn url_ok(s: &str) -> bool {
    reqwest::Url::parse(s).is_ok_and(|u| {
        matches!(u.scheme(), "https" | "http")
            && u.host().is_some()
            && u.username().is_empty()
            && u.password().is_none()
            && u.query().is_none()
            && u.fragment().is_none()
    })
}
pub async fn list(pool: &SqlitePool, root: &Path) -> Result<Vec<Value>> {
    let mut out = vec![];
    for c in model::list(pool).await? {
        let mut issues = vec![];
        if c.provider == "openai-compatible" && !url_ok(c.endpoint.as_deref().unwrap_or("")) {
            issues.push("缺少有效服务地址")
        }
        if !crate::adapters::model::PROVIDERS.contains(&c.provider.as_str()) {
            issues.push("未知对话适配器")
        }
        out.push(json!({"id":c.id,"kind":"chat","provider":c.provider,"models":{"chat":c.model},"credential":c.api_key.is_some(),"issues":issues}));
    }
    for c in media_rows(root)? {
        let external = crate::adapters::external::is_external(&c);
        let mut models = json!({});
        let mut issues = vec![];
        for k in ["tts", "image", "video"] {
            if let Some(m) = c.models[k].as_str().filter(|v| !v.trim().is_empty()) {
                if external || c.provider != "piper" || k == "tts" {
                    models[k] = json!(m)
                }
            }
        }
        if external {
            if !c.command.as_deref().is_some_and(executable) {
                issues.push("外部适配器不存在或不可执行")
            }
        } else if c.provider == "piper" {
            if !executable(if c.endpoint.is_empty() {
                "piper"
            } else {
                &c.endpoint
            }) {
                issues.push("找不到 Piper")
            }
            if !models["tts"]
                .as_str()
                .is_some_and(|v| Path::new(v).is_file())
            {
                issues.push("找不到 Piper 音色文件")
            }
        } else {
            if !crate::adapters::media::BUILTIN_PROVIDERS.contains(&c.provider.as_str()) {
                issues.push("未知媒体适配器")
            }
            if !url_ok(&c.endpoint) {
                issues.push("缺少有效服务地址")
            }
            if c.api_key.as_deref().unwrap_or("").is_empty() {
                issues.push("未配置媒体凭据")
            }
        }
        if models == json!({}) {
            issues.push("未配置生成模型")
        }
        out.push(json!({"id":c.id,"kind":"media","provider":c.provider,"models":models,"external":external,"image_ops":c.models["image_ops"],"references":c.models["references"],"credential":c.api_key.is_some(),"issues":issues}));
    }
    Ok(out)
}
pub async fn add(
    pool: &SqlitePool,
    root: &Path,
    chat: Option<ModelProfile>,
    cfg: Option<MediaProviderConfig>,
) -> Result<Value> {
    let (id, kind) = match (&chat, &cfg) {
        (Some(c), None) => (&c.id, "chat"),
        (None, Some(c)) => (&c.id, "media"),
        _ => return Err(invalid("请选择一种配置")),
    };
    if id.trim().is_empty() || list(pool, root).await?.iter().any(|c| c["id"] == *id) {
        return Err(invalid("配置 ID 为空或已存在，请使用新 ID"));
    }
    if let Some(c) = &chat {
        if c.provider == "openai-compatible" && c.endpoint.is_none()
            || c.endpoint.as_ref().is_some_and(|s| !url_ok(s))
        {
            return Err(invalid("需要有效的 HTTP 服务地址"));
        }
        model::upsert(pool, c).await?;
    }
    if let Some(c) = &cfg {
        if !crate::adapters::external::is_external(c) {
            if !crate::adapters::media::BUILTIN_PROVIDERS.contains(&c.provider.as_str()) {
                return Err(invalid("外部供应商需要 --command"));
            }
            if c.provider == "piper" {
                if c.models.get("image").is_some() || c.models.get("video").is_some() {
                    return Err(invalid("Piper 仅支持 tts"));
                }
            } else if !url_ok(&c.endpoint) {
                return Err(invalid("需要有效的 HTTP 服务地址"));
            }
        }
        media::save_provider(root, c)?;
    }
    Ok(json!({"id":id,"kind":kind}))
}
pub async fn test(pool: &SqlitePool, root: &Path, id: &str) -> Result<Value> {
    let rows = list(pool, root).await?;
    let mut selected = rows.iter().filter(|r| r["id"] == id);
    let row = selected.next().ok_or_else(|| invalid("找不到供应商配置"))?;
    if selected.next().is_some() {
        return Err(invalid("对话与媒体配置重名，请使用各自的旧入口检查"));
    }
    if row["issues"] != json!([]) {
        return Ok(json!({"ok":false,"check":"configuration","issues":row["issues"]}));
    }
    if row["kind"] == "chat" {
        let ok = tokio::time::timeout(Duration::from_secs(12), model::test(pool, id))
            .await
            .is_ok_and(|r| r.is_ok_and(|t| t.reachable));
        return Ok(json!({"ok":ok,"check":if row["provider"]=="mock"{"mock"}else{"chat"}}));
    }
    let c = media::load_provider(root, id)?;
    if row["external"] == true || c.provider == "piper" {
        return Ok(json!({"ok":true,"check":"local_dependencies","remote_verified":false}));
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| invalid("无法创建连接"))?;
    Ok(match client.head(&c.endpoint).send().await {
        Ok(response) => {
            json!({"ok":true,"check":"http_reachable","http_status":response.status().as_u16(),"credentials_verified":false})
        }
        Err(_) => json!({"ok":false,"check":"http_reachable"}),
    })
}
