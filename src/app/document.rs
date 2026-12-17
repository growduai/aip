//! 文档工作区用例（detailed-design §8）：授权、导入解析、检索、展示。
//! 冲突/PatchSet 在 §8.3/§8.4 体系（下一里程碑切片）。

use std::path::Path;

use serde::Serialize;
use sqlx::SqlitePool;

use crate::adapters::objects;
use crate::core::pathsafe;
use crate::error::{Result, VpeopleError};
use crate::ids;
use crate::services::parser;

pub const ACCESS_LEVELS: &[&str] = &[
    "read", "draft", "edit-copy", "overwrite", "external-send", "delete",
];
pub const DEFAULT_FORMATS: &[&str] = &["md", "txt"];

#[derive(Debug, Serialize)]
pub struct Grant {
    pub grant_id: String,
    pub root_path: String,
    pub access_levels: Vec<String>,
    pub formats: Vec<String>,
    pub status: String,
    pub granted_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DocumentInfo {
    pub document_id: String,
    pub person_id: String,
    pub grant_id: String,
    pub rel_path: String,
    pub current_revision: i64,
    pub status: String,
}

#[derive(Debug, Serialize)]
pub struct ImportOutcome {
    pub document_id: String,
    pub source_id: String,
    pub revision: i64,
    pub blocks: usize,
    pub chunks: usize,
    pub original_hash: String,
}

#[derive(Debug, Serialize, Clone)]
pub struct SearchHit {
    pub source_id: String,
    pub source_revision: i64,
    pub chunk_id: String,
    pub span_start: usize,
    pub span_end: usize,
    pub heading_path: String,
    pub text: String,
}

fn slugify(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else if c == '-' || c == '_' { '-' } else { '-' })
        .collect();
    let trimmed = cleaned.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "doc".to_string()
    } else {
        trimmed.chars().take(32).collect()
    }
}

fn suffix() -> String {
    ids::new_id().chars().filter(|c| c.is_ascii_hexdigit()).take(4).collect()
}

pub async fn grant_add(
    pool: &SqlitePool,
    dir: &Path,
    access_levels: &[String],
    formats: &[String],
) -> Result<Grant> {
    if access_levels.is_empty() {
        return Err(VpeopleError::Usage("--access 至少需要一级（如 read）".into()));
    }
    for a in access_levels {
        if !ACCESS_LEVELS.contains(&a.as_str()) {
            return Err(VpeopleError::Usage(format!(
                "未知授权级别 {a}（支持：{}）",
                ACCESS_LEVELS.join(",")
            )));
        }
    }
    let real = std::fs::canonicalize(dir)
        .map_err(|_| VpeopleError::Usage(format!("目录不存在：{}", dir.display())))?;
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
        .map(|(grant_id, root_path, access_levels, formats, status)| Grant {
            grant_id,
            root_path,
            access_levels: serde_json::from_str(&access_levels).unwrap_or_default(),
            formats: serde_json::from_str(&formats).unwrap_or_default(),
            status,
            granted_at: String::new(),
        })
        .collect())
}

pub async fn grant_revoke(pool: &SqlitePool, grant_id: &str) -> Result<()> {
    let res = sqlx::query("UPDATE workspace_grants SET status='revoked', revoked_at=? WHERE grant_id=? AND status='active'")
        .bind(ids::now_iso())
        .bind(grant_id)
        .execute(pool)
        .await?;
    if res.rows_affected() == 0 {
        return Err(VpeopleError::Usage(format!("授权不存在或已撤销：{grant_id}")));
    }
    crate::services::audit::record(pool, None, None, "user", "document.revoked", serde_json::json!({"grant_id": grant_id})).await?;
    Ok(())
}

/// 找到覆盖 realpath 的活跃授权（多条时取最长前缀根）。
async fn find_grant(pool: &SqlitePool, real: &Path) -> Result<Grant> {
    let grants = grant_list(pool)
        .await?
        .into_iter()
        .filter(|g| g.status == "active");
    let s = real.display().to_string();
    let mut best: Option<Grant> = None;
    for g in grants {
        let root = g.root_path.trim_end_matches('/');
        if (s == g.root_path || s.starts_with(&format!("{root}/")))
            && best.as_ref().map_or(true, |b| g.root_path.len() > b.root_path.len())
        {
            best = Some(g);
        }
    }
    best.ok_or_else(|| {
        VpeopleError::PathEscaped(format!(
            "路径不在任何授权目录内（先 vp document workspace add）：{}",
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
    let real = std::fs::canonicalize(file_path)
        .map_err(|_| VpeopleError::PathEscaped(file_path.display().to_string()))?;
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
        Some(e) if e.eq_ignore_ascii_case("md") => (parser::MD_PARSE_VERSION, parser::parse_markdown(&text)?),
        Some(e) if e.eq_ignore_ascii_case("txt") => (parser::TXT_PARSE_VERSION, parser::parse_txt(&text)?),
        Some(other) => return Err(VpeopleError::FormatNotAllowed(other.to_string())),
        None => return Err(VpeopleError::FormatNotAllowed("(无扩展名)".into())),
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
        .map_err(|_| VpeopleError::PathEscaped(real.display().to_string()))?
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
    p.file_stem().and_then(|s| s.to_str()).unwrap_or("doc").to_string()
}

/// FTS5 检索（D3）：查询 ≥3 字符走 trigram MATCH（bm25 rank）；
/// 更短查询回退 LIKE 扫描（限 50k 行内）。
pub async fn search(pool: &SqlitePool, person_id: &str, query: &str, top_k: usize) -> Result<Vec<SearchHit>> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(vec![]);
    }
    if query.chars().count() >= 3 {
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
        .bind(format!("\"{query}\""))
        .bind(person_id)
        .bind(top_k as i64)
        .fetch_all(pool)
        .await?;
        return Ok(rows
            .into_iter()
            .map(|(source_id, source_revision, chunk_id, span_start, span_end, heading_path, text)| SearchHit {
                source_id,
                source_revision,
                chunk_id,
                span_start: span_start as usize,
                span_end: span_end as usize,
                heading_path,
                text,
            })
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
        .map(|(source_id, source_revision, chunk_id, span_start, span_end, heading_path, text)| SearchHit {
            source_id,
            source_revision,
            chunk_id,
            span_start: span_start as usize,
            span_end: span_end as usize,
            heading_path,
            text,
        })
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
        .map(|(document_id, grant_id, rel_path, current_revision, status)| DocumentInfo {
            person_id: person_id.to_string(),
            document_id,
            grant_id,
            rel_path,
            current_revision,
            status,
        })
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
            .ok_or_else(|| VpeopleError::DocumentMissing(document_id.to_string()))?;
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
    .ok_or_else(|| VpeopleError::DocumentMissing(format!("{document_id}@{rev}")))?;
    let bytes = objects::read_object(ws_root, &blocks_hash).await?;
    Ok(serde_json::from_slice(&bytes)?)
}
