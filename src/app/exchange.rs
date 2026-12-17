//! `.vpeople` 导入导出（detailed-design §13）。
//! 导出：ZIP + 根部 vpeople.json manifest；person/ + blobs/<sha256>。
//! 导入：识别 → staging 校验（路径/限额/哈希，§12.5）→ 同 ID 冲突转新副本
//! → 原子写入。密钥永不入包。

use std::io::{Read, Write as _};
use std::path::Path;

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::adapters::objects;
use crate::core::timeline::{self, TreeEntry};
use crate::error::{Result, VpeopleError};
use crate::ids;

pub const FORMAT: &str = "vpeople";
pub const FORMAT_VERSION: u32 = 1;
// 归档限额（§12.5）
const MAX_ENTRIES: usize = 10_000;
const MAX_TOTAL_UNCOMPRESSED: u64 = 1024 * 1024 * 1024;
const MAX_RATIO: u64 = 100;

#[derive(Debug, Serialize, Deserialize)]
pub struct Manifest {
    pub format: String,
    pub format_version: u32,
    pub package_id: String,
    pub person_id: String,
    pub display_name: String,
    pub exported_at: String,
    pub person_revision: String,
    pub entries: Vec<ManifestEntry>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ManifestEntry {
    pub path: String,
    pub size: u64,
    pub media_type: String,
    pub sha256: String,
}

/// 导出：快照当前分支头树 → ZIP。
pub async fn export(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
    output: &Path,
) -> Result<Manifest> {
    let (display_name, branch): (String, String) =
        sqlx::query_as("SELECT display_name, current_branch FROM people WHERE person_id=?")
            .bind(person_id)
            .fetch_optional(pool)
            .await?
            .ok_or_else(|| VpeopleError::Usage(format!("Person 不存在：{person_id}")))?;
    // 无提交则先提交一次（导出必须指向确定 revision）
    let head = timeline::head(pool, person_id, &branch).await?;
    let head = match head {
        Some(h) => h,
        None => timeline::commit(pool, ws_root, person_id, &branch, "auto: export", "user").await?,
    };
    let (tree_hash,): (String,) = sqlx::query_as("SELECT tree_hash FROM commits WHERE commit_id=?")
        .bind(&head)
        .fetch_one(pool)
        .await?;
    let entries = timeline::tree_entries(pool, ws_root, &tree_hash).await?;

    let manifest = Manifest {
        format: FORMAT.into(),
        format_version: FORMAT_VERSION,
        package_id: ids::new_id(),
        person_id: person_id.to_string(),
        display_name,
        exported_at: ids::now_iso(),
        person_revision: head.clone(),
        entries: entries
            .iter()
            .map(|e| ManifestEntry {
                path: format!("person/{}", e.path),
                size: e.size as u64,
                media_type: if e.kind == "meta" {
                    "application/json".into()
                } else {
                    "text/plain".into()
                },
                sha256: e.hash.trim_start_matches("sha256:").to_string(),
            })
            .collect(),
    };

    let file = std::fs::File::create(output)?;
    let mut zip = zip::ZipWriter::new(file);
    let opts: zip::write::SimpleFileOptions = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let mut add_bytes = |path: &str, bytes: &[u8]| -> Result<()> {
        zip.start_file(path, opts.clone())
            .map_err(|e| VpeopleError::Io(std::io::Error::new(std::io::ErrorKind::Other, e)))?;
        zip.write_all(bytes)?;
        Ok(())
    };
    add_bytes(
        "vpeople.json",
        serde_json::to_string_pretty(&manifest)?.as_bytes(),
    )?;
    // person.json 投影
    let projection = serde_json::json!({
        "schema_version": 1, "person_id": person_id,
        "display_name": manifest.display_name,
        "exported_revision": head,
    });
    add_bytes(
        "person/person.json",
        serde_json::to_string_pretty(&projection)?.as_bytes(),
    )?;
    // 历史（沿首父）
    let log = timeline::log(pool, &head, 10_000).await?;
    let _ = &head;
    add_bytes(
        "person/history/commits.json",
        serde_json::to_string_pretty(&log)?.as_bytes(),
    )?;
    // 树条目（内容 + 元数据）
    let mut seen_blobs = std::collections::HashSet::new();
    for e in &entries {
        let body = objects::read_object(ws_root, &e.hash).await?; // 重要路径校验哈希（§4.4）
        add_bytes(&format!("person/{}", e.path), &body)?;
        let meta_line =
            serde_json::json!({"path": e.path, "kind": e.kind, "meta": e.meta}).to_string();
        add_bytes(
            &format!("person/{}.meta.json", e.path),
            meta_line.as_bytes(),
        )?;
        if seen_blobs.insert(e.hash.clone()) {
            add_bytes(
                &format!("blobs/{}", e.hash.trim_start_matches("sha256:")),
                &body,
            )?;
        }
    }
    zip.finish()
        .map_err(|e| VpeopleError::Io(std::io::Error::new(std::io::ErrorKind::Other, e)))?;
    crate::services::audit::record(pool, None, Some(person_id), "user", "export.created",
        serde_json::json!({"output": output.display().to_string(), "revision": head, "entries": entries.len()}))
        .await?;
    Ok(manifest)
}

/// 导入管线（§13.3）：识别→解包校验→预览→写入；同 person_id → 新副本 ID。
pub async fn import(pool: &SqlitePool, ws_root: &Path, file: &Path) -> Result<(String, Manifest)> {
    let f = std::fs::File::open(file)
        .map_err(|_| VpeopleError::Usage(format!("文件不存在：{}", file.display())))?;
    // 1 识别：ZIP 头（不看扩展名）
    let mut archive =
        zip::ZipArchive::new(f).map_err(|_| VpeopleError::Usage("不是有效的 ZIP 归档".into()))?;
    // 2 解包校验（§12.5 限额 + 路径）
    if archive.len() > MAX_ENTRIES {
        return Err(VpeopleError::PolicyDenied(format!(
            "条目数超限：{}",
            archive.len()
        )));
    }
    let manifest_bytes = extract(&mut archive, "vpeople.json")?;
    let manifest: Manifest = serde_json::from_slice(&manifest_bytes)
        .map_err(|_| VpeopleError::Usage("manifest 无效".into()))?;
    if manifest.format != FORMAT {
        return Err(VpeopleError::Usage(format!(
            "格式标识不符：{}",
            manifest.format
        )));
    }
    if manifest.format_version != FORMAT_VERSION {
        return Err(VpeopleError::Usage(format!(
            "不支持的 format_version：{}",
            manifest.format_version
        )));
    }
    // 逐条目校验哈希与限额
    let mut total: u64 = 0;
    for e in &manifest.entries {
        let body = extract(&mut archive, &e.path)?;
        total += body.len() as u64;
        if e.size != body.len() as u64 {
            return Err(VpeopleError::PolicyDenied(format!(
                "条目大小不符：{}",
                e.path
            )));
        }
        let actual = ids::sha256_hex(&body);
        if actual != e.sha256 {
            return Err(VpeopleError::PolicyDenied(format!(
                "条目哈希不符：{}",
                e.path
            )));
        }
        if total > MAX_TOTAL_UNCOMPRESSED {
            return Err(VpeopleError::PolicyDenied("解压总量超限".into()));
        }
    }
    // 3 冲突预览：同 person_id → 新副本 ID（永不静默覆盖）
    let conflict: Option<(String,)> =
        sqlx::query_as("SELECT person_id FROM people WHERE person_id=?")
            .bind(&manifest.person_id)
            .fetch_optional(pool)
            .await?;
    let new_person_id = if conflict.is_some() {
        ids::new_id()
    } else {
        manifest.person_id.clone()
    };

    // 4 写入：people 行 + 对象 + 活表重建
    let now = ids::now_iso();
    sqlx::query(
        "INSERT INTO people (person_id, display_name, bio, current_branch, created_at, updated_at) \
         VALUES (?, ?, '导入副本', 'main', ?, ?)",
    )
    .bind(&new_person_id)
    .bind(&manifest.display_name)
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await?;
    for e in &manifest.entries {
        let body = extract(&mut archive, &e.path)?;
        let blob_hash = e.sha256.clone();
        objects::put_object(
            ws_root,
            pool,
            &body,
            &e.media_type,
            &format!("import:{}", manifest.package_id),
        )
        .await?;
        let _ = blob_hash;
    }
    // 树条目恢复（去 person/ 前缀，映射到新 person_id）
    let mut restored: Vec<TreeEntry> = Vec::new();
    for e in &manifest.entries {
        if !e.path.starts_with("person/")
            || e.path.ends_with(".meta.json")
            || e.path.ends_with("person.json")
            || e.path.ends_with("commits.json")
        {
            continue;
        }
        let rel = e.path.trim_start_matches("person/").to_string();
        let meta_path = format!("person/{rel}.meta.json");
        let meta_bytes = extract(&mut archive, &meta_path)?;
        let mv: serde_json::Value = serde_json::from_slice(&meta_bytes)?;
        restored.push(TreeEntry {
            path: rel,
            kind: mv["kind"].as_str().unwrap_or("meta").to_string(),
            hash: e.sha256.clone(), // 对象库用裸哈希寻址（与 put_object 一致）
            size: e.size as i64,
            meta: mv["meta"].clone(),
        });
    }
    crate::app::timeline_ops::restore_tree(pool, ws_root, &new_person_id, &restored).await?;
    crate::services::audit::record(
        pool,
        None,
        Some(&new_person_id),
        "user",
        "import.completed",
        serde_json::json!({"package_id": manifest.package_id, "source_person": manifest.person_id,
                           "was_conflict": conflict.is_some(), "entries": manifest.entries.len()}),
    )
    .await?;
    Ok((new_person_id, manifest))
}

fn extract<R: Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
    name: &str,
) -> Result<Vec<u8>> {
    let mut f = archive
        .by_name(name)
        .map_err(|_| VpeopleError::Usage(format!("归档缺少条目：{name}")))?;
    // 路径安全（§12.5）：拒绝绝对路径与 `..`
    if name.starts_with('/') || name.split('/').any(|c| c == "..") {
        return Err(VpeopleError::PolicyDenied(format!("非法归档路径：{name}")));
    }
    let mut buf = Vec::new();
    f.read_to_end(&mut buf)?;
    Ok(buf)
}
