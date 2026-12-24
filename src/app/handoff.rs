//! 按人员和提交读取单一文档。不会导出记忆、凭据或其他文档。
use crate::adapters::objects;
use crate::error::{AipError, Result};
use serde_json::{json, Value};
use sqlx::SqlitePool;
use std::path::Path;

pub async fn export(
    pool: &SqlitePool,
    root: &Path,
    person_id: &str,
    commit: &str,
    document: Option<&str>,
) -> Result<Value> {
    let (hash,): (String,) =
        sqlx::query_as("SELECT tree_hash FROM commits WHERE person_id=? AND commit_id=?")
            .bind(person_id)
            .bind(commit)
            .fetch_optional(pool)
            .await?
            .ok_or_else(|| AipError::Usage("当前数字人没有此提交".into()))?;
    let tree = objects::read_object(root, &hash).await?;
    if crate::ids::sha256_hex(&tree) != hash {
        return Err(AipError::Usage("提交树校验失败".into()));
    }
    let entries = crate::core::timeline::tree_entries(pool, root, &hash).await?;
    let mut result = json!({"person_id":person_id,"person_revision":commit,"tree_hash":hash});
    if let Some(id) = document {
        let entry = entries
            .iter()
            .find(|e| e.path == format!("documents/{id}") && e.kind == "doc_ref")
            .ok_or_else(|| AipError::Usage("提交中没有此文档".into()))?;
        let bytes = objects::read_object(root, &entry.hash).await?;
        if crate::ids::sha256_hex(&bytes) != entry.hash {
            return Err(AipError::Usage("文档对象校验失败".into()));
        }
        let content =
            String::from_utf8(bytes).map_err(|_| AipError::Usage("仅支持 UTF-8 文档".into()))?;
        result["document"] = json!({"id":id, "revision":entry.meta["revision"],
            "sha256":entry.hash, "content":content});
    }
    Ok(result)
}

pub async fn voice_settings(pool: &SqlitePool, dir: &Path, person: &str) -> Result<Value> {
    let manifest: Value = serde_json::from_slice(&std::fs::read(dir.join("manifest.json"))?)?;
    let bytes = std::fs::read(dir.join("model.json"))?;
    let model: Value = serde_json::from_slice(&bytes)?;
    let voice = &model["voice"];
    let stored: Option<(String,)> =
        sqlx::query_as("SELECT tree_hash FROM commits WHERE person_id=? AND commit_id=?")
            .bind(person)
            .bind(manifest["person_revision"].as_str())
            .fetch_optional(pool)
            .await?;
    if manifest["person_id"] != person
        || stored.is_none_or(|(hash,)| manifest["tree_hash"] != hash)
        || model["person"] != manifest["person"]
        || manifest["files"]["model.json"] != crate::ids::sha256_hex(&bytes)
        || voice["voice_id"]
            .as_str()
            .is_none_or(|id| id.trim().is_empty())
        || !voice["speed"].is_number()
        || !voice["pitch"].is_number()
    {
        return Err(AipError::Usage("数字人生产模型不匹配或音色参数缺失".into()));
    }
    Ok(
        json!({"voice_setting":{"voice_id":voice["voice_id"],"speed":voice["speed"],
                               "pitch":voice["pitch"],"vol":1.0}}),
    )
}
