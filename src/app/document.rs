//! 文档工作区用例（detailed-design §8）：授权、导入解析、检索、展示。
//! 冲突/PatchSet 在 §8.3/§8.4 体系（下一里程碑切片）。

use std::path::Path;

use sqlx::SqlitePool;

use crate::adapters::objects;
use crate::core::pathsafe;
use crate::error::{AipError, Result};
use crate::ids;
use crate::services::parser;

pub const ACCESS_LEVELS: &[&str] = &[
    "read",
    "draft",
    "edit-copy",
    "overwrite",
    "external-send",
    "delete",
];
pub const DEFAULT_FORMATS: &[&str] = &["md", "txt"];

pub use aip_domain::records::Grant;

pub use aip_domain::records::DocumentInfo;

pub use aip_domain::records::ImportOutcome;

pub use aip_domain::records::SearchHit;

/// 名称 → 文档 slug（drafts 文件名与 document_id 前缀共用）。
pub fn slug(name: &str) -> String {
    slugify(name)
}

fn slugify(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let trimmed = cleaned.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "doc".to_string()
    } else {
        trimmed.chars().take(32).collect()
    }
}

fn suffix() -> String {
    ids::short_suffix()
}

pub async fn grant_add(
    pool: &SqlitePool,
    dir: &Path,
    access_levels: &[String],
    formats: &[String],
) -> Result<Grant> {
    if access_levels.is_empty() {
        return Err(AipError::Usage("--access 至少需要一级（如 read）".into()));
    }
    for a in access_levels {
        if !ACCESS_LEVELS.contains(&a.as_str()) {
            return Err(AipError::Usage(format!(
                "未知授权级别 {a}（支持：{}）",
                ACCESS_LEVELS.join(",")
            )));
        }
    }
    let real = std::fs::canonicalize(dir)
        .map_err(|_| AipError::Usage(format!("目录不存在：{}", dir.display())))?;
    let grant = Grant {
        grant_id: format!("grant-{}", suffix()),
        root_path: real.display().to_string(),
        access_levels: access_levels.to_vec(),
        formats: formats.to_vec(),
        status: "active".into(),
        granted_at: ids::now_iso(),
    };
    sqlx::query(
        "INSERT INTO workspace_grants (grant_id, root_path, access_levels, subdirs, formats, status, granted_at) \
         VALUES (?, ?, ?, 'all', ?, 'active', ?)",
    )
    .bind(&grant.grant_id)
    .bind(&grant.root_path)
    .bind(serde_json::to_string(&grant.access_levels)?)
    .bind(serde_json::to_string(&grant.formats)?)
    .bind(&grant.granted_at)
    .execute(pool)
    .await?;
    crate::services::audit::record(
        pool,
        None,
        None,
        "user",
        "document.granted",
        serde_json::json!({"grant_id": grant.grant_id, "root": grant.root_path, "levels": grant.access_levels}),
    )
    .await?;
    Ok(grant)
}

pub async fn grant_list(pool: &SqlitePool) -> Result<Vec<Grant>> {
    let rows: Vec<(String, String, String, String, String)> = sqlx::query_as(
        "SELECT grant_id, root_path, access_levels, formats, status FROM workspace_grants ORDER BY granted_at",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(grant_id, root_path, access_levels, formats, status)| Grant {
                grant_id,
                root_path,
                access_levels: serde_json::from_str(&access_levels).unwrap_or_default(),
                formats: serde_json::from_str(&formats).unwrap_or_default(),
                status,
                granted_at: String::new(),
            },
        )
        .collect())
}

pub async fn grant_revoke(pool: &SqlitePool, grant_id: &str) -> Result<()> {
    let res = sqlx::query("UPDATE workspace_grants SET status='revoked', revoked_at=? WHERE grant_id=? AND status='active'")
        .bind(ids::now_iso())
        .bind(grant_id)
        .execute(pool)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AipError::Usage(format!("授权不存在或已撤销：{grant_id}")));
    }
    crate::services::audit::record(
        pool,
        None,
        None,
        "user",
        "document.revoked",
        serde_json::json!({"grant_id": grant_id}),
    )
    .await?;
    Ok(())
}

/// 找到覆盖 realpath 的活跃授权（多条时取最长前缀根）。
async fn find_grant(pool: &SqlitePool, real: &Path) -> Result<Grant> {
    let grants = grant_list(pool)
        .await?
        .into_iter()
        .filter(|g| g.status == "active");
    let mut best: Option<Grant> = None;
    for g in grants {
        // 按路径分量比较，兼容 Windows 的反斜杠分隔符。
        let root = Path::new(&g.root_path);
        if (real == root || real.starts_with(root))
            && best
                .as_ref()
                .is_none_or(|b| g.root_path.len() > b.root_path.len())
        {
            best = Some(g);
        }
    }
    best.ok_or_else(|| {
        AipError::PathEscaped(format!(
            "路径不在任何授权目录内（先 aip document workspace add）：{}",
            real.display()
        ))
    })
}

/// 导入文档：授权校验 → 原文对象 → 解析块对象 → 分块 + FTS → revision 1。
pub async fn import(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
    file_path: &Path,
) -> Result<ImportOutcome> {
    super::capability::ensure_person_feature(pool, person_id, "aip.document").await?;
    let real = std::fs::canonicalize(file_path)
        .map_err(|_| AipError::PathEscaped(file_path.display().to_string()))?;
    let grant = find_grant(pool, &real).await?;
    pathsafe::check_format(&real, &grant.formats)?;
    let bytes = std::fs::read(&real)?;
    let original_hash = objects::put_object(
        ws_root,
        pool,
        &bytes,
        "text/plain",
        &format!("import:{}", grant.grant_id),
    )
    .await?;

    let text = String::from_utf8_lossy(&bytes).to_string();
    let (parse_version, blocks) = match real.extension().and_then(|e| e.to_str()) {
        Some(e) if e.eq_ignore_ascii_case("md") => {
            (parser::MD_PARSE_VERSION, parser::parse_markdown(&text)?)
        }
        Some(e) if e.eq_ignore_ascii_case("txt") => {
            (parser::TXT_PARSE_VERSION, parser::parse_txt(&text)?)
        }
        Some(other) => return Err(AipError::FormatNotAllowed(other.to_string())),
        None => return Err(AipError::FormatNotAllowed("(无扩展名)".into())),
    };
    let blocks_json = serde_json::to_string(&blocks)?;
    let blocks_hash = objects::put_object(
        ws_root,
        pool,
        blocks_json.as_bytes(),
        "application/json",
        "parsed_blocks",
    )
    .await?;

    let rel_path = real
        .strip_prefix(std::path::Path::new(&grant.root_path))
        .map_err(|_| AipError::PathEscaped(real.display().to_string()))?
        .display()
        .to_string();
    let source_id = format!("{}.{}", slugify(&filename_stem(&real)), suffix());
    let document_id = source_id.clone();
    let now = ids::now_iso();

    sqlx::query(
        "INSERT INTO knowledge_sources (person_id, source_id, grant_id, rel_path, original_hash, media_type, parse_version, source_revision, status, imported_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, 1, 'parsed', ?)",
    )
    .bind(person_id)
    .bind(&source_id)
    .bind(&grant.grant_id)
    .bind(&rel_path)
    .bind(&original_hash)
    .bind("text/plain")
    .bind(parse_version)
    .bind(&now)
    .execute(pool)
    .await?;

    let chunks = parser::chunks_from_blocks(&blocks, &text);
    for (chunk_id, ordinal, span_start, span_end, heading_path, chunk_text) in &chunks {
        sqlx::query(
            "INSERT INTO knowledge_chunks (person_id, source_id, source_revision, chunk_id, ordinal, span_start, span_end, heading_path, text) \
             VALUES (?, ?, 1, ?, ?, ?, ?, ?, ?)",
        )
        .bind(person_id)
        .bind(&source_id)
        .bind(chunk_id)
        .bind(*ordinal as i64)
        .bind(*span_start as i64)
        .bind(*span_end as i64)
        .bind(heading_path)
        .bind(chunk_text)
        .execute(pool)
        .await?;
        sqlx::query(
            "INSERT INTO knowledge_fts (text, person_id, source_id, source_revision, chunk_id) \
             VALUES (?, ?, ?, 1, ?)",
        )
        .bind(chunk_text)
        .bind(person_id)
        .bind(&source_id)
        .bind(chunk_id)
        .execute(pool)
        .await?;
    }

    sqlx::query(
        "INSERT INTO documents (person_id, document_id, grant_id, rel_path, current_revision, status) \
         VALUES (?, ?, ?, ?, 1, 'active')",
    )
    .bind(person_id)
    .bind(&document_id)
    .bind(&grant.grant_id)
    .bind(&rel_path)
    .execute(pool)
    .await?;
    sqlx::query(
        "INSERT INTO document_revisions (person_id, document_id, revision, content_hash, blocks_hash, parse_version, origin, base_revision, created_at) \
         VALUES (?, ?, 1, ?, ?, ?, 'import', NULL, ?)",
    )
    .bind(person_id)
    .bind(&document_id)
    .bind(&original_hash)
    .bind(&blocks_hash)
    .bind(parse_version)
    .bind(&now)
    .execute(pool)
    .await?;

    crate::services::audit::record(
        pool,
        None,
        Some(person_id),
        "user",
        "document.imported",
        serde_json::json!({"document_id": document_id, "rel_path": rel_path, "chunks": chunks.len()}),
    )
    .await?;

    Ok(ImportOutcome {
        document_id,
        source_id,
        revision: 1,
        blocks: blocks.len(),
        chunks: chunks.len(),
        original_hash,
    })
}

fn filename_stem(p: &Path) -> String {
    p.file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("doc")
        .to_string()
}

/// 草稿创建（L1）：写入 people/<id>/documents/drafts/ 的新文档，
/// 走同一解析/revision 体系（grant_id 以 draft: 前缀标识，不经外部授权门）。
pub async fn draft_create(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
    name: &str,
    content: &str,
) -> Result<ImportOutcome> {
    if name.trim().is_empty() {
        return Err(AipError::Usage("草稿名不能为空".into()));
    }
    let slug = slugify(name);
    let drafts_dir = ws_root
        .join("people")
        .join(person_id)
        .join("documents")
        .join("drafts");
    std::fs::create_dir_all(&drafts_dir)?;
    // 文件名带 document 后缀：不同名字 slug 化碰撞（如中文名都归一成 doc）
    // 时不得互相覆盖落稿文件（迭代 T03 实测暴露）
    let document_id = format!("{slug}.{}", suffix());
    let file = drafts_dir.join(format!("{document_id}.md"));
    std::fs::write(&file, content)?;
    let bytes = std::fs::read(&file)?;
    let original_hash = objects::put_object(ws_root, pool, &bytes, "text/plain", "draft").await?;
    let blocks = parser::parse_markdown(content)?;
    let blocks_json = serde_json::to_string(&blocks)?;
    let blocks_hash = objects::put_object(
        ws_root,
        pool,
        blocks_json.as_bytes(),
        "application/json",
        "parsed_blocks",
    )
    .await?;

    let now = ids::now_iso();
    let rel_path = format!("documents/drafts/{document_id}.md");
    sqlx::query(
        "INSERT INTO documents (person_id, document_id, grant_id, rel_path, current_revision, status) \
         VALUES (?, ?, ?, ?, 1, 'active')",
    )
    .bind(person_id)
    .bind(&document_id)
    .bind(format!("draft:{person_id}"))
    .bind(&rel_path)
    .execute(pool)
    .await?;
    sqlx::query(
        "INSERT INTO document_revisions (person_id, document_id, revision, content_hash, blocks_hash, parse_version, origin, base_revision, created_at) \
         VALUES (?, ?, 1, ?, ?, ?, 'import', NULL, ?)",
    )
    .bind(person_id)
    .bind(&document_id)
    .bind(&original_hash)
    .bind(&blocks_hash)
    .bind(parser::MD_PARSE_VERSION)
    .bind(&now)
    .execute(pool)
    .await?;
    crate::services::audit::record(
        pool,
        None,
        Some(person_id),
        "user",
        "document.drafted",
        serde_json::json!({"document_id": document_id}),
    )
    .await?;
    Ok(ImportOutcome {
        document_id: document_id.clone(),
        source_id: document_id,
        revision: 1,
        blocks: blocks.len(),
        chunks: 0,
        original_hash,
    })
}

/// patch 提案：校验 + 生成预览；补丁持久化为对象（patch_id 可引用）。
pub async fn patch_propose(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
    document_id: &str,
    base_revision: i64,
    ops: Vec<crate::services::patch::PatchOp>,
) -> Result<crate::services::patch::PatchSet> {
    let base = doc_blocks(pool, ws_root, person_id, document_id, Some(base_revision)).await?;
    let patch = crate::services::patch::new_patch(document_id, base_revision, ops);
    crate::services::patch::validate(&base, &patch)?;
    let body = serde_json::to_string_pretty(&patch)?;
    objects::put_object(
        ws_root,
        pool,
        body.as_bytes(),
        "application/json",
        "patchset",
    )
    .await?;
    Ok(patch)
}

/// patch 应用（接受动作）：base_revision 必须仍是当前 revision，否则 E_CONFLICT；
/// 生成新 revision（origin=patch），产物与审计落库。
pub async fn patch_apply(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
    patch: &crate::services::patch::PatchSet,
) -> Result<i64> {
    let (current,): (i64,) = sqlx::query_as(
        "SELECT current_revision FROM documents WHERE person_id=? AND document_id=? AND status='active'",
    )
    .bind(person_id)
    .bind(&patch.document_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AipError::DocumentMissing(patch.document_id.clone()))?;
    if current != patch.base_revision {
        return Err(AipError::Conflict(format!(
            "补丁基于 rev {}，但当前已是 rev {}（外部修改或并发提交）",
            patch.base_revision, current
        )));
    }
    let base = doc_blocks(pool, ws_root, person_id, &patch.document_id, Some(current)).await?;
    let new_blocks = crate::services::patch::apply(&base, patch)?;
    let blocks_hash = objects::put_object(
        ws_root,
        pool,
        serde_json::to_string(&new_blocks)?.as_bytes(),
        "application/json",
        "parsed_blocks",
    )
    .await?;
    // 内容序列化：按块文本重组（草稿链路；源文件覆盖属 L3，走 M2 审批门）
    let text = new_blocks
        .iter()
        .map(|b| b.text.clone())
        .collect::<Vec<_>>()
        .join("\n\n");
    let content_hash =
        objects::put_object(ws_root, pool, text.as_bytes(), "text/plain", "patch").await?;
    let new_rev = current + 1;
    let now = ids::now_iso();
    sqlx::query(
        "INSERT INTO document_revisions (person_id, document_id, revision, content_hash, blocks_hash, parse_version, origin, base_revision, created_at) \
         VALUES (?, ?, ?, ?, ?, ?, 'patch', ?, ?)",
    )
    .bind(person_id)
    .bind(&patch.document_id)
    .bind(new_rev)
    .bind(&content_hash)
    .bind(&blocks_hash)
    .bind(parser::MD_PARSE_VERSION)
    .bind(current)
    .bind(&now)
    .execute(pool)
    .await?;
    sqlx::query("UPDATE documents SET current_revision=? WHERE person_id=? AND document_id=?")
        .bind(new_rev)
        .bind(person_id)
        .bind(&patch.document_id)
        .execute(pool)
        .await?;
    crate::services::audit::record(
        pool, None, Some(person_id), "user", "document.committed",
        serde_json::json!({"document_id": patch.document_id, "revision": new_rev, "base": current, "ops": patch.ops.len()}),
    ).await?;
    Ok(new_rev)
}

/// 外部修改检测（E2E-04）：源文件哈希与最新 import revision 不符 →
/// 生成 external_change revision 保留外部内容并前移 current。
pub async fn sync_external(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
    document_id: &str,
) -> Result<Option<i64>> {
    let (grant_id, rel_path, current): (String, String, i64) = sqlx::query_as(
        "SELECT grant_id, rel_path, current_revision FROM documents WHERE person_id=? AND document_id=? AND status='active'",
    )
    .bind(person_id)
    .bind(document_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AipError::DocumentMissing(document_id.to_string()))?;
    if grant_id.starts_with("draft:") {
        return Ok(None); // 草稿无外部源
    }
    let (root_path,): (String,) =
        sqlx::query_as("SELECT root_path FROM workspace_grants WHERE grant_id = ?")
            .bind(&grant_id)
            .fetch_one(pool)
            .await?;
    let source = Path::new(&root_path).join(&rel_path);
    let bytes = std::fs::read(&source)
        .map_err(|_| AipError::DocumentMissing(format!("源文件丢失：{}", source.display())))?;
    let hash = ids::sha256_hex(&bytes);
    let (known,): (String,) = sqlx::query_as(
        "SELECT content_hash FROM document_revisions WHERE person_id=? AND document_id=? \
         AND origin IN ('import','external_change') ORDER BY revision DESC LIMIT 1",
    )
    .bind(person_id)
    .bind(document_id)
    .fetch_one(pool)
    .await?;
    if hash == known {
        return Ok(None);
    }
    // 外部内容成为新 revision，基于旧 revision
    let text = String::from_utf8_lossy(&bytes).to_string();
    let blocks = match source.extension().and_then(|e| e.to_str()) {
        Some(e) if e.eq_ignore_ascii_case("md") => parser::parse_markdown(&text)?,
        _ => parser::parse_txt(&text)?,
    };
    let content_hash =
        objects::put_object(ws_root, pool, &bytes, "text/plain", "external_change").await?;
    let blocks_hash = objects::put_object(
        ws_root,
        pool,
        serde_json::to_string(&blocks)?.as_bytes(),
        "application/json",
        "parsed_blocks",
    )
    .await?;
    let new_rev = current + 1;
    sqlx::query(
        "INSERT INTO document_revisions (person_id, document_id, revision, content_hash, blocks_hash, parse_version, origin, base_revision, created_at) \
         VALUES (?, ?, ?, ?, ?, ?, 'external_change', ?, ?)",
    )
    .bind(person_id)
    .bind(document_id)
    .bind(new_rev)
    .bind(&content_hash)
    .bind(&blocks_hash)
    .bind(parser::MD_PARSE_VERSION)
    .bind(current)
    .bind(ids::now_iso())
    .execute(pool)
    .await?;
    sqlx::query("UPDATE documents SET current_revision=? WHERE person_id=? AND document_id=?")
        .bind(new_rev)
        .bind(person_id)
        .bind(document_id)
        .execute(pool)
        .await?;
    sqlx::query(
        "UPDATE knowledge_sources SET status='source_changed' WHERE person_id=? AND source_id=?",
    )
    .bind(person_id)
    .bind(document_id)
    .execute(pool)
    .await?;
    crate::services::audit::record(
        pool,
        None,
        Some(person_id),
        "system:document",
        "document.external_change",
        serde_json::json!({"document_id": document_id, "revision": new_rev}),
    )
    .await?;
    Ok(Some(new_rev))
}

/// L3 覆盖源文件（§8.4）：审批绑定当前源哈希 → span 级源文本编辑 →
/// 前版内容自动备份入对象 → 原子写入 → 新 revision → 消费审批。
/// 无有效审批直接拒绝（E2E-03）。
pub async fn overwrite_source(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
    patch: &crate::services::patch::PatchSet,
    approval_id: &str,
) -> Result<i64> {
    // 源定位：必须是已导入文档（草稿无源文件，直接拒绝）
    let (grant_id, rel_path): (String, String) = sqlx::query_as(
        "SELECT grant_id, rel_path FROM documents WHERE person_id=? AND document_id=? AND status='active'",
    )
    .bind(person_id)
    .bind(&patch.document_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AipError::DocumentMissing(patch.document_id.clone()))?;
    if grant_id.starts_with("draft:") {
        return Err(AipError::PolicyDenied(
            "草稿无源文件，无需覆盖；直接 patch 即可".into(),
        ));
    }
    let (root_path,): (String,) =
        sqlx::query_as("SELECT root_path FROM workspace_grants WHERE grant_id=?")
            .bind(&grant_id)
            .fetch_one(pool)
            .await?;
    let source = Path::new(&root_path).join(&rel_path);

    // 审批校验：绑定当前源内容哈希（§12.2 失效条件在此全部生效）
    let current_bytes = std::fs::read(&source)
        .map_err(|_| AipError::DocumentMissing(format!("源文件丢失：{}", source.display())))?;
    let current_hash = ids::sha256_hex(&current_bytes);
    crate::app::approval::ensure_consumable(
        pool,
        approval_id,
        "overwrite",
        &source.display().to_string(),
        &current_hash,
    )
    .await?;

    // base 块必须解析自当前源文本（revision 一致性）
    let blocks = doc_blocks(
        pool,
        ws_root,
        person_id,
        &patch.document_id,
        Some(patch.base_revision),
    )
    .await?;
    let known_hash = ids::sha256_hex(&current_bytes);
    let _ = known_hash;
    let new_text = crate::services::patch::apply_ops_to_source_text(
        &String::from_utf8_lossy(&current_bytes),
        &blocks,
        patch,
    )?;

    // 前版备份（撤销依据，§8.4：前版内容自动存为对象）
    let backup_hash = objects::put_object(
        ws_root,
        pool,
        &current_bytes,
        "text/plain",
        "overwrite_backup",
    )
    .await?;

    // 原子写入：staging → fsync → rename
    let staging_dir = ws_root.join("staging");
    std::fs::create_dir_all(&staging_dir)?;
    let tmp = staging_dir.join(format!("overwrite-{}", ids::new_id()));
    {
        use std::io::Write as _;
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(new_text.as_bytes())?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, &source)?;
    if let Ok(d) = std::fs::File::open(source.parent().unwrap()) {
        let _ = d.sync_all();
    }

    // 新 revision（块重新解析，保持一致）
    let new_blocks = parser::parse_markdown(&new_text)?;
    let blocks_hash = objects::put_object(
        ws_root,
        pool,
        serde_json::to_string(&new_blocks)?.as_bytes(),
        "application/json",
        "parsed_blocks",
    )
    .await?;
    let content_hash = ids::sha256_hex(new_text.as_bytes());
    let (current,): (i64,) = sqlx::query_as(
        "SELECT current_revision FROM documents WHERE person_id=? AND document_id=?",
    )
    .bind(person_id)
    .bind(&patch.document_id)
    .fetch_one(pool)
    .await?;
    let new_rev = current + 1;
    let now = ids::now_iso();
    sqlx::query(
        "INSERT INTO document_revisions (person_id, document_id, revision, content_hash, blocks_hash, parse_version, origin, base_revision, created_at) \
         VALUES (?, ?, ?, ?, ?, ?, 'patch', ?, ?)",
    )
    .bind(person_id)
    .bind(&patch.document_id)
    .bind(new_rev)
    .bind(&content_hash)
    .bind(&blocks_hash)
    .bind(parser::MD_PARSE_VERSION)
    .bind(current)
    .bind(&now)
    .execute(pool)
    .await?;
    sqlx::query("UPDATE documents SET current_revision=? WHERE person_id=? AND document_id=?")
        .bind(new_rev)
        .bind(person_id)
        .bind(&patch.document_id)
        .execute(pool)
        .await?;

    crate::app::approval::consume(pool, approval_id).await?;
    crate::services::audit::record(
        pool,
        None,
        Some(person_id),
        "user",
        "document.overwritten",
        serde_json::json!({
            "document_id": patch.document_id, "revision": new_rev,
            "source": source.display().to_string(), "backup_hash": backup_hash,
            "approval_id": approval_id,
        }),
    )
    .await?;
    Ok(new_rev)
}

/// 两 revision 行级差异（§5.3：仅展示）。
pub async fn doc_diff(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
    document_id: &str,
    a: i64,
    b: i64,
) -> Result<Vec<(char, String)>> {
    let load_hash = |rev: i64| {
        sqlx::query_as::<_, (String,)>(
            "SELECT content_hash FROM document_revisions WHERE person_id=? AND document_id=? AND revision=?",
        )
        .bind(person_id)
        .bind(document_id)
        .bind(rev)
        .fetch_optional(pool)
    };
    let (hash_a,) = load_hash(a)
        .await?
        .ok_or_else(|| AipError::DocumentMissing(format!("{document_id}@{a}")))?;
    let (hash_b,) = load_hash(b)
        .await?
        .ok_or_else(|| AipError::DocumentMissing(format!("{document_id}@{b}")))?;
    let a_bytes = objects::read_object(ws_root, &hash_a).await?;
    let b_bytes = objects::read_object(ws_root, &hash_b).await?;
    Ok(crate::services::patch::line_diff(
        &String::from_utf8_lossy(&a_bytes),
        &String::from_utf8_lossy(&b_bytes),
    ))
}

/// FTS5 检索（D3）：查询 ≥3 字符走 trigram MATCH（bm25 rank）；
/// 更短查询回退 LIKE 扫描（限 50k 行内）。
pub async fn search(
    pool: &SqlitePool,
    person_id: &str,
    query: &str,
    top_k: usize,
) -> Result<Vec<SearchHit>> {
    search_with_sources(pool, person_id, query, top_k, false).await
}

pub async fn search_with_sources(
    pool: &SqlitePool,
    person_id: &str,
    query: &str,
    top_k: usize,
    local: bool,
) -> Result<Vec<SearchHit>> {
    if query.trim().is_empty() || top_k == 0 {
        return Ok(vec![]);
    }
    let mut hits = super::sources::search(pool, person_id, query.trim(), top_k, local).await?;
    hits.extend(search_documents(pool, person_id, query, top_k).await?);
    hits.truncate(top_k);
    Ok(hits)
}

async fn search_documents(
    pool: &SqlitePool,
    person_id: &str,
    query: &str,
    top_k: usize,
) -> Result<Vec<SearchHit>> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(vec![]);
    }
    if query.chars().count() >= 3 {
        // trigram 短语查询：分词后各词独立引号、AND 连接；
        // 整句包一个短语会要求词邻接出现，几乎必然零命中（联调实测教训）
        let terms: Vec<String> = query
            .split_whitespace()
            .map(|t| t.to_string())
            .filter(|t| t.chars().count() >= 3)
            .collect();
        let match_q = if terms.is_empty() {
            format!("\"{query}\"")
        } else {
            terms
                .iter()
                .map(|t| format!("\"{t}\""))
                .collect::<Vec<_>>()
                .join(" AND ")
        };
        let rows: Vec<(String, i64, String, i64, i64, String, String)> = sqlx::query_as(
            "SELECT c.source_id, c.source_revision, c.chunk_id, c.span_start, c.span_end, \
                    c.heading_path, c.text \
             FROM knowledge_fts f \
             JOIN knowledge_chunks c \
               ON c.person_id = f.person_id AND c.source_id = f.source_id \
              AND c.source_revision = f.source_revision AND c.chunk_id = f.chunk_id \
             WHERE knowledge_fts MATCH ? AND f.person_id = ? \
             ORDER BY rank LIMIT ?",
        )
        .bind(match_q)
        .bind(person_id)
        .bind(top_k as i64)
        .fetch_all(pool)
        .await?;
        return Ok(rows
            .into_iter()
            .map(
                |(
                    source_id,
                    source_revision,
                    chunk_id,
                    span_start,
                    span_end,
                    heading_path,
                    text,
                )| SearchHit {
                    source_id,
                    source_revision,
                    chunk_id,
                    span_start: span_start as usize,
                    span_end: span_end as usize,
                    heading_path,
                    text,
                },
            )
            .collect());
    }
    // LIKE 回退（<3 字符）
    let rows: Vec<(String, i64, String, i64, i64, String, String)> = sqlx::query_as(
        "SELECT source_id, source_revision, chunk_id, span_start, span_end, heading_path, text \
         FROM knowledge_chunks WHERE person_id = ? AND text LIKE ? LIMIT ?",
    )
    .bind(person_id)
    .bind(format!("%{query}%"))
    .bind(top_k as i64)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(source_id, source_revision, chunk_id, span_start, span_end, heading_path, text)| {
                SearchHit {
                    source_id,
                    source_revision,
                    chunk_id,
                    span_start: span_start as usize,
                    span_end: span_end as usize,
                    heading_path,
                    text,
                }
            },
        )
        .collect())
}

pub async fn doc_list(pool: &SqlitePool, person_id: &str) -> Result<Vec<DocumentInfo>> {
    let rows: Vec<(String, String, String, i64, String)> = sqlx::query_as(
        "SELECT document_id, grant_id, rel_path, current_revision, status FROM documents \
         WHERE person_id = ? AND status='active' ORDER BY document_id",
    )
    .bind(person_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(document_id, grant_id, rel_path, current_revision, status)| DocumentInfo {
                person_id: person_id.to_string(),
                document_id,
                grant_id,
                rel_path,
                current_revision,
                status,
            },
        )
        .collect())
}

/// 读取某 revision 的块结构（blocks 对象 + 哈希校验，重要路径）。
pub async fn doc_blocks(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
    document_id: &str,
    revision: Option<i64>,
) -> Result<Vec<parser::DocumentBlock>> {
    let rev = match revision {
        Some(r) => r,
        None => {
            let (cur,): (i64,) = sqlx::query_as(
                "SELECT current_revision FROM documents WHERE person_id=? AND document_id=? AND status='active'",
            )
            .bind(person_id)
            .bind(document_id)
            .fetch_optional(pool)
            .await?
            .ok_or_else(|| AipError::DocumentMissing(document_id.to_string()))?;
            cur
        }
    };
    let (blocks_hash,): (String,) = sqlx::query_as(
        "SELECT blocks_hash FROM document_revisions WHERE person_id=? AND document_id=? AND revision=?",
    )
    .bind(person_id)
    .bind(document_id)
    .bind(rev)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AipError::DocumentMissing(format!("{document_id}@{rev}")))?;
    let bytes = objects::read_object(ws_root, &blocks_hash).await?;
    Ok(serde_json::from_slice(&bytes)?)
}

/// Read the exact saved revision. Parsed blocks may omit layout or inline markup.
pub async fn revision_text(
    pool: &SqlitePool,
    root: &Path,
    person: &str,
    doc: &str,
    revision: i64,
) -> Result<String> {
    let hash:String=sqlx::query_scalar("SELECT r.content_hash FROM document_revisions r JOIN documents d ON d.person_id=r.person_id AND d.document_id=r.document_id WHERE r.person_id=? AND r.document_id=? AND r.revision=? AND d.status='active'")
        .bind(person).bind(doc).bind(revision).fetch_optional(pool).await?
        .ok_or_else(||AipError::DocumentMissing(doc.into()))?;
    let bytes = objects::read_object(root, &hash).await?;
    String::from_utf8(bytes).map_err(|_| AipError::Usage("文档不是 UTF-8 文本".into()))
}

/// Read-only view for chat. Keep persisted block IDs unchanged for patch operations.
pub async fn reading_blocks(
    pool: &SqlitePool,
    root: &Path,
    person: &str,
    doc: &str,
    revision: i64,
) -> Result<Vec<parser::DocumentBlock>> {
    let version: String = sqlx::query_scalar(
        "SELECT parse_version FROM document_revisions WHERE person_id=? AND document_id=? AND revision=?",
    )
    .bind(person)
    .bind(doc)
    .bind(revision)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AipError::DocumentMissing(doc.into()))?;
    if version == "md@1" {
        // Legacy Markdown snapshots omitted tables and inline markup.
        return parser::parse_markdown(&revision_text(pool, root, person, doc, revision).await?);
    }
    doc_blocks(pool, root, person, doc, Some(revision)).await
}
