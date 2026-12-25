//! Portable presentation from one immutable Studio commit. Never read live recipes.
use crate::{
    adapters::objects,
    error::{AipError, Result},
    ids,
};
use serde_json::{json, Value};
use sqlx::SqlitePool;
use std::{io::Write, path::Path};

pub async fn export(
    pool: &SqlitePool,
    root: &Path,
    id: &str,
    commit: &str,
    out: &Path,
) -> Result<Value> {
    let mut manifest = super::handoff::export(pool, root, id, commit, None).await?;
    let entries =
        crate::core::timeline::tree_entries(pool, root, manifest["tree_hash"].as_str().unwrap())
            .await?;
    let mut published = entries
        .iter()
        .filter(|e| e.path.starts_with("persona/") && e.meta["status"] == "published");
    let persona = published
        .next()
        .ok_or_else(|| AipError::ConfigMissing("先发布人格，再保存 Studio 版本".into()))?;
    if published.next().is_some() {
        return Err(AipError::Conflict("同一提交存在多个人格正本".into()));
    }
    let text = objects::read_object(root, &persona.hash).await?;
    if !std::str::from_utf8(&text).is_ok_and(|s| !s.trim().is_empty()) {
        return Err(AipError::Usage("人格正文无效".into()));
    }
    let binding = |path: &str| {
        entries
            .iter()
            .find(|e| e.path == path)
            .map(|e| &e.meta)
            .ok_or_else(|| AipError::ConfigMissing(format!("缺少 {path}")))
    };
    let profile = &binding("presentation/video")?["identity"];
    let steps = &profile["candidates"];
    if steps.is_null() {
        return Err(AipError::ConfigMissing(
            "需要 Studio 保存的完整候选和样音".into(),
        ));
    }
    let sound = binding("presentation/voice")?;
    if profile["voice"] != *sound
        || sound["model"] != profile["settings"]["voice_id"]
        || profile["tts"] != steps["voice"]["recipe"]["model"]
    {
        return Err(AipError::Conflict("提交中的音色与样音不一致".into()));
    }
    let parent = out
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    let mut zip = zip::ZipWriter::new(tmp.as_file_mut());
    let opts =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let mut files = json!({});
    let mut add = |name: &str, b: &[u8]| -> Result<()> {
        zip.start_file(name, opts).map_err(std::io::Error::other)?;
        zip.write_all(b)?;
        files[name] = json!(ids::sha256_hex(b));
        Ok(())
    };
    add("persona.md", &text)?;
    let mut paths = json!({});
    for role in super::studio::STEPS {
        if !super::studio::valid_candidate(root, steps, role).await {
            return Err(AipError::Conflict(format!("未确认或损坏的候选 {role}")));
        }
        let bytes = super::studio::read(root, &steps[role]).await?;
        let ext = match role {
            "brand" => {
                if std::str::from_utf8(&bytes).unwrap_or_default().trim() != profile["brand"] {
                    return Err(AipError::Conflict("品牌不一致".into()));
                }
                continue;
            }
            "voice" => {
                if bytes.starts_with(b"RIFF") {
                    "wav"
                } else {
                    "mp3"
                }
            }
            _ => {
                if profile["assets"][role] != steps[role]["hash"] {
                    return Err(AipError::Conflict(format!("素材不一致 {role}")));
                }
                if matches!(role, "intro" | "outro") {
                    "mp4"
                } else {
                    "png"
                }
            }
        };
        let path = format!("assets/{role}.{ext}");
        add(&path, &bytes)?;
        paths[role] = json!(path);
    }
    let model = json!({"format":"aip.presentation.v1","person_id":id,"person_revision":commit,
        "persona":"persona.md","persona_revision":persona.path.trim_start_matches("persona/"),
        "brand":profile["brand"],"voice":profile["settings"],"tts":profile["tts"],"assets":paths});
    add("model.json", &serde_json::to_vec_pretty(&model)?)?;
    manifest["files"] = files;
    zip.start_file("manifest.json", opts)
        .map_err(std::io::Error::other)?;
    zip.write_all(&serde_json::to_vec_pretty(&manifest)?)?;
    zip.finish().map_err(std::io::Error::other)?;
    tmp.persist_noclobber(out).map_err(|e| e.error)?;
    Ok(manifest)
}
