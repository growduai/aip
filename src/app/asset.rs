//! `aip asset`：身份素材登记（vai aip.md §四，解 X1——身份素材进不去）。
//!
//! 只装事实：素材文件本体入内容寻址对象库（objects/<hash>，与生成产物同一存储），
//! SQLite 登记归属、种类、许可与哈希。**同 (person, hash) 幂等**——重复登记返回既有行。
//! 不做时间线提交（与 presentation configure 同口径：登记 + 审计，提交由人显式做）。

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::path::Path;

use crate::adapters::objects;
use crate::error::{AipError, Result};
use crate::ids;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Asset {
    pub asset_id: String,
    pub person_id: String,
    pub kind: String,
    pub content_hash: String,
    pub format: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    pub registered_at: String,
}

#[derive(Debug, Serialize)]
pub struct AssetAdded {
    #[serde(flatten)]
    pub asset: Asset,
    /// false = 同 (person, hash) 已登记过，幂等返回既有行
    pub registered: bool,
}

pub const KINDS: [&str; 5] = ["image", "voice", "video", "font", "other"];

/// 扩展名 → (kind, media_type)。未知扩展名归 other。
fn infer_kind(path: &Path) -> (&'static str, &'static str) {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "gif" => ("image", "image"),
        "wav" | "mp3" | "flac" | "m4a" | "ogg" => ("voice", "audio"),
        "mp4" | "mov" | "webm" | "mkv" => ("video", "video"),
        "ttf" | "otf" | "woff" | "woff2" => ("font", "font"),
        _ => ("other", "application/octet-stream"),
    }
}

pub async fn add(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
    file: &Path,
    kind: Option<&str>,
    license: Option<&str>,
    notes: Option<&str>,
) -> Result<AssetAdded> {
    // Person 必须在
    let exists: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM people WHERE person_id=?")
        .bind(person_id)
        .fetch_one(pool)
        .await?;
    if exists == 0 {
        return Err(AipError::PersonMissing(person_id.to_string()));
    }

    let bytes = std::fs::read(file)
        .map_err(|e| AipError::Usage(format!("素材文件读不到（{}）：{e}", file.display())))?;
    let (inferred_kind, media_type) = infer_kind(file);
    let kind = match kind {
        Some(k) => {
            if !KINDS.contains(&k) {
                return Err(AipError::Usage(format!(
                    "--kind 要是 {} 之一，收到：{k}",
                    KINDS.join("|")
                )));
            }
            k.to_string()
        }
        None => inferred_kind.to_string(),
    };
    let format = file
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();

    let content_hash =
        objects::put_object(ws_root, pool, &bytes, media_type, "asset:source").await?;

    // 幂等：同 (person, hash) 已登记 → 返回既有行
    if let Some(existing) = find_by_hash(pool, person_id, &content_hash).await? {
        return Ok(AssetAdded {
            asset: existing,
            registered: false,
        });
    }

    let asset_id = ids::new_id();
    let now = ids::now_iso();
    sqlx::query(
        "INSERT INTO assets (asset_id, person_id, kind, content_hash, format, source_path, \
         license, notes, registered_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&asset_id)
    .bind(person_id)
    .bind(&kind)
    .bind(&content_hash)
    .bind(&format)
    .bind(file.display().to_string())
    .bind(license.unwrap_or_default())
    .bind(notes.unwrap_or_default())
    .bind(&now)
    .execute(pool)
    .await?;

    crate::services::audit::record(
        pool,
        None,
        Some(person_id),
        "user",
        "asset.registered",
        serde_json::json!({
            "asset_id": asset_id, "kind": kind, "content_hash": content_hash,
            "license": license.unwrap_or_default(),
        }),
    )
    .await?;

    Ok(AssetAdded {
        asset: Asset {
            asset_id,
            person_id: person_id.to_string(),
            kind,
            content_hash,
            format,
            source_path: Some(file.display().to_string()),
            license: license.map(|s| s.to_string()).filter(|s| !s.is_empty()),
            notes: notes.map(|s| s.to_string()).filter(|s| !s.is_empty()),
            registered_at: now,
        },
        registered: true,
    })
}

pub async fn list(pool: &SqlitePool, person_id: &str) -> Result<Vec<Asset>> {
    let rows: Vec<(
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
    )> = sqlx::query_as(
        "SELECT asset_id, kind, content_hash, format, source_path, license, notes, \
             registered_at FROM assets WHERE person_id=? ORDER BY registered_at",
    )
    .bind(person_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(asset_id, kind, content_hash, format, source_path, license, notes, registered_at)| {
                Asset {
                    asset_id,
                    person_id: person_id.to_string(),
                    kind,
                    content_hash,
                    format,
                    source_path: Some(source_path).filter(|s| !s.is_empty()),
                    license: Some(license).filter(|s| !s.is_empty()),
                    notes: Some(notes).filter(|s| !s.is_empty()),
                    registered_at,
                }
            },
        )
        .collect())
}

/// 素材详情：登记行 + 对象库里的实际位置（objects/<hash[0..2]>/<hash>）。
pub async fn show(pool: &SqlitePool, ws_root: &Path, asset_id: &str) -> Result<serde_json::Value> {
    let asset = fetch(pool, asset_id).await?;
    let object_path = objects::objects_dir(ws_root)
        .join(&asset.content_hash[0..2])
        .join(&asset.content_hash);
    Ok(serde_json::json!({
        "asset": asset,
        "object_path": object_path.display().to_string(),
        "object_exists": object_path.exists(),
    }))
}

/// 移除登记行（不删对象库内容——内容寻址存储可能被其他记录引用）。
pub async fn remove(pool: &SqlitePool, asset_id: &str) -> Result<Asset> {
    let asset = fetch(pool, asset_id).await?;
    sqlx::query("DELETE FROM assets WHERE asset_id=?")
        .bind(asset_id)
        .execute(pool)
        .await?;
    crate::services::audit::record(
        pool,
        None,
        Some(&asset.person_id),
        "user",
        "asset.removed",
        serde_json::json!({"asset_id": asset_id, "content_hash": asset.content_hash}),
    )
    .await?;
    Ok(asset)
}

async fn fetch(pool: &SqlitePool, asset_id: &str) -> Result<Asset> {
    let row: Option<(
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
    )> = sqlx::query_as(
        "SELECT person_id, kind, content_hash, format, source_path, license, notes, \
             registered_at FROM assets WHERE asset_id=?",
    )
    .bind(asset_id)
    .fetch_optional(pool)
    .await?;
    let Some((person_id, kind, content_hash, format, source_path, license, notes, registered_at)) =
        row
    else {
        return Err(AipError::Usage(format!("素材登记不存在：{asset_id}")));
    };
    Ok(Asset {
        asset_id: asset_id.to_string(),
        person_id,
        kind,
        content_hash,
        format,
        source_path: Some(source_path).filter(|s| !s.is_empty()),
        license: Some(license).filter(|s| !s.is_empty()),
        notes: Some(notes).filter(|s| !s.is_empty()),
        registered_at,
    })
}

async fn find_by_hash(
    pool: &SqlitePool,
    person_id: &str,
    content_hash: &str,
) -> Result<Option<Asset>> {
    let all = list(pool, person_id).await?;
    Ok(all.into_iter().find(|a| a.content_hash == content_hash))
}
