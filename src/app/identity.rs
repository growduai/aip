//! Import the delivery subset of an AIM v3 model. Never follow paths outside its directory.
use crate::{
    adapters::objects,
    error::{AipError, Result},
    ids,
};
use serde_json::{json, Value};
use sqlx::SqlitePool;
use std::path::Path;
const ROLES: [(&str, &str); 4] = [
    ("portrait", "/assets/mascot"),
    ("logo", "/assets/logo"),
    ("intro", "/brand/clips/intro"),
    ("outro", "/brand/clips/outro"),
];

fn required<'a>(v: &'a Value, key: &str) -> Result<&'a str> {
    v.pointer(key)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| AipError::ConfigMissing(format!("缺少 {key}")))
}
pub async fn import(
    pool: &SqlitePool,
    root: &Path,
    id: &str,
    file: &Path,
    logo: Option<&Path>,
) -> Result<Value> {
    let base = file
        .canonicalize()?
        .parent()
        .ok_or_else(|| AipError::Usage("需要模型文件".into()))?
        .to_owned();
    let v: Value = serde_json::from_slice(&std::fs::read(file)?)?;
    if v["schema"] != 3 {
        return Err(AipError::Usage("需要 AIM schema 3".into()));
    }
    let name = required(&v, "/brand/name")?;
    let voice = required(&v, "/voice/voice_id")?;
    let bindings = super::presentation::list(pool, id).await?;
    let channel = |key: &str| {
        bindings
            .iter()
            .find(|(k, b)| k == key && !b.provider.trim().is_empty())
            .map(|(_, b)| b)
            .ok_or_else(|| AipError::ConfigMissing(format!("请先配置 {key} 通道")))
    };
    let sound = channel("voice")?;
    if sound.model.as_deref() != Some(voice) {
        return Err(AipError::Conflict("voice 通道音色与模型不一致".into()));
    }
    let mut video = serde_json::to_value(channel("video")?)?;
    let mut profile = json!({"settings":{"voice_id":voice},"brand":name,"voice":sound,"assets":{}});
    for k in ["speed", "pitch", "emotion"] {
        let x = &v["voice"][k];
        if x.is_number() || (k == "emotion" && x.is_string()) {
            profile["settings"][k] = x.clone();
        }
    }
    for (role, key) in ROLES {
        let path = if let ("logo", Some(path)) = (role, logo) {
            path.to_owned()
        } else {
            let rel = Path::new(required(&v, key)?);
            if rel.is_absolute() {
                return Err(AipError::PolicyDenied("模型路径必须相对".into()));
            }
            let path = base.join(rel).canonicalize()?;
            if !path.starts_with(&base) {
                return Err(AipError::PolicyDenied("素材超出模型目录".into()));
            }
            path
        };
        if !path.is_file() {
            return Err(AipError::Usage(format!("{role} 不是文件")));
        }
        let bytes = std::fs::read(path)?;
        let mime = if matches!(role, "intro" | "outro") {
            if bytes.get(4..8) != Some(b"ftyp") {
                return Err(AipError::Usage(format!("{role} 需要 MP4")));
            }
            "video/mp4"
        } else {
            if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
                return Err(AipError::Usage(format!("{role} 需要 PNG")));
            }
            "image/png"
        };
        profile["assets"][role] =
            json!(objects::put_object(root, pool, &bytes, mime, "identity").await?);
    }
    video["identity"] = profile.clone();
    super::presentation::bind_value(pool, id, "video", &video).await?;
    Ok(profile)
}

pub async fn stage(
    pool: &SqlitePool,
    root: &Path,
    id: &str,
    rev: Option<&str>,
    dir: &Path,
    render: bool,
) -> Result<Option<Value>> {
    let live:Option<String>=sqlx::query_scalar("SELECT binding FROM presentations WHERE person_id=? AND channel='video' AND revision_id='live'").bind(id).fetch_optional(pool).await?;
    let live: Value = serde_json::from_str(live.as_deref().unwrap_or("null"))?;
    let mut video = Value::Null;
    let mut sound = Value::Null;
    if let Some(rev) = rev {
        let tree: String =
            sqlx::query_scalar("SELECT tree_hash FROM commits WHERE commit_id=? AND person_id=?")
                .bind(rev)
                .bind(id)
                .fetch_one(pool)
                .await?;
        for e in crate::core::timeline::tree_entries(pool, root, &tree).await? {
            match e.path.as_str() {
                "presentation/video" => video = e.meta,
                "presentation/voice" => sound = e.meta,
                _ => (),
            }
        }
    }
    if video["identity"].is_null() && live["identity"].is_null() {
        return Ok(None);
    }
    if video != live || video["identity"]["voice"] != sound {
        return Err(AipError::Conflict(
            "请先提交一致的数字人配置并使用同版本任务".into(),
        ));
    }
    let current = super::presentation::list(pool, id).await?;
    if !current
        .iter()
        .any(|(k, b)| k == "voice" && json!(b) == sound)
    {
        return Err(AipError::Conflict("音色绑定已变化".into()));
    }
    let profile = &video["identity"];
    for (role, _) in ROLES {
        let hash = required(profile, &format!("/assets/{role}"))?;
        if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(AipError::Usage("素材摘要无效".into()));
        }
        let bytes = objects::read_object(root, hash).await?;
        if render {
            use std::io::Write;
            let path = dir.join(format!("identity-{role}"));
            if path.is_symlink() {
                return Err(AipError::PolicyDenied("素材路径为链接".into()));
            }
            if path.exists() {
                if ids::sha256_hex(&std::fs::read(path)?) != hash {
                    return Err(AipError::Conflict("素材摘要不一致".into()));
                }
            } else {
                let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
                tmp.write_all(&bytes)?;
                tmp.persist_noclobber(path).map_err(|e| e.error)?;
            }
        }
    }
    let mut output = profile.clone();
    if render {
        output.as_object_mut().unwrap().remove("candidates");
    }
    Ok(Some(output))
}

pub async fn current(pool: &SqlitePool, root: &Path, id: &str) -> Result<Option<Value>> {
    let rev:Option<String>=sqlx::query_scalar("SELECT b.head_commit_id FROM branches b JOIN people p ON p.person_id=b.person_id AND p.current_branch=b.name WHERE p.person_id=?").bind(id).fetch_optional(pool).await?.flatten();
    stage(pool, root, id, rev.as_deref(), root, false).await
}
