//! 时间线编排（detailed-design §5.2/§5.4）：revert/restore、merge 裁决流程。

use sqlx::SqlitePool;
use std::path::Path;

use crate::core::timeline::{self, TreeEntry};
use crate::error::{AipError, Result};
use crate::ids;

/// 树 → 活表重建（§5.2 revert/merge 的落地步骤）：删除树外路径，恢复树内内容。
pub async fn restore_tree(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
    entries: &[TreeEntry],
) -> Result<()> {
    use std::collections::HashSet;
    let keep: HashSet<&str> = entries.iter().map(|e| e.path.as_str()).collect();

    // knowledge：树外删除，树内恢复（原文对象重解析 → chunks + FTS）
    let ks: Vec<(String,)> =
        sqlx::query_as("SELECT source_id FROM knowledge_sources WHERE person_id=?")
            .bind(person_id)
            .fetch_all(pool)
            .await?;
    for (sid,) in ks {
        if !keep.contains(&format!("knowledge/{sid}").as_str()) {
            sqlx::query("DELETE FROM knowledge_chunks WHERE person_id=? AND source_id=?")
                .bind(person_id)
                .bind(&sid)
                .execute(pool)
                .await?;
            sqlx::query("DELETE FROM knowledge_sources WHERE person_id=? AND source_id=?")
                .bind(person_id)
                .bind(&sid)
                .execute(pool)
                .await?;
        }
    }
    // documents：树外软删
    let docs: Vec<(String,)> =
        sqlx::query_as("SELECT document_id FROM documents WHERE person_id=? AND status='active'")
            .bind(person_id)
            .fetch_all(pool)
            .await?;
    for (d,) in docs {
        if !keep.contains(&format!("documents/{d}").as_str()) {
            sqlx::query(
                "UPDATE documents SET status='deleted' WHERE person_id=? AND document_id=?",
            )
            .bind(person_id)
            .bind(&d)
            .execute(pool)
            .await?;
        }
    }
    // memories：树外删除，树内恢复
    let mems: Vec<(String,)> = sqlx::query_as("SELECT memory_id FROM memories WHERE person_id=?")
        .bind(person_id)
        .fetch_all(pool)
        .await?;
    for (m,) in mems {
        if !keep.contains(&format!("memories/{m}").as_str()) {
            sqlx::query("DELETE FROM memories WHERE person_id=? AND memory_id=?")
                .bind(person_id)
                .bind(&m)
                .execute(pool)
                .await?;
        }
    }
    // skills：树外删除，树内恢复
    let skills: Vec<(String,)> = sqlx::query_as("SELECT skill_id FROM skills WHERE person_id=?")
        .bind(person_id)
        .fetch_all(pool)
        .await?;
    for (s,) in skills {
        if !keep.contains(&format!("skills/{s}").as_str()) {
            sqlx::query("DELETE FROM skills WHERE person_id=? AND skill_id=?")
                .bind(person_id)
                .bind(&s)
                .execute(pool)
                .await?;
        }
    }
    // persona：树外删除（契约行；文件保留不碍事）
    let personas: Vec<(String,)> =
        sqlx::query_as("SELECT revision_id FROM persona_revisions WHERE person_id=?")
            .bind(person_id)
            .fetch_all(pool)
            .await?;
    for (r,) in personas {
        if !keep.contains(&format!("persona/{r}").as_str()) {
            sqlx::query("DELETE FROM persona_revisions WHERE person_id=? AND revision_id=?")
                .bind(person_id)
                .bind(&r)
                .execute(pool)
                .await?;
        }
    }
    // 恢复树内条目
    for e in entries {
        match e.path.split_once('/') {
            Some(("knowledge", sid)) => {
                let exists: Option<(String,)> = sqlx::query_as(
                    "SELECT source_id FROM knowledge_sources WHERE person_id=? AND source_id=?",
                )
                .bind(person_id)
                .bind(sid)
                .fetch_optional(pool)
                .await?;
                if exists.is_none() {
                    let rel = e.meta["rel_path"].as_str().unwrap_or("restored");
                    let mt = e.meta["media_type"].as_str().unwrap_or("text/plain");
                    // 原文对象仍在 objects/ → 重解析恢复 chunks + FTS
                    let bytes = crate::adapters::objects::read_object(ws_root, &e.hash).await?;
                    let text = String::from_utf8_lossy(&bytes).to_string();
                    let blocks = if sid.ends_with(".md") || rel.ends_with(".md") {
                        crate::services::parser::parse_markdown(&text)?
                    } else {
                        crate::services::parser::parse_txt(&text)?
                    };
                    sqlx::query(
                        "INSERT INTO knowledge_sources (person_id, source_id, grant_id, rel_path, original_hash, media_type, parse_version, source_revision, status, imported_at) \
                         VALUES (?, ?, '-restored-', ?, ?, ?, ?, 1, 'parsed', ?)",
                    )
                    .bind(person_id).bind(sid).bind(rel).bind(&e.hash).bind(mt)
                    .bind(crate::services::parser::MD_PARSE_VERSION)
                    .bind(ids::now_iso())
                    .execute(pool).await?;
                    let chunks = crate::services::parser::chunks_from_blocks(&blocks, &text);
                    for (chunk_id, ordinal, span_start, span_end, heading_path, chunk_text) in
                        &chunks
                    {
                        sqlx::query(
                            "INSERT INTO knowledge_chunks (person_id, source_id, source_revision, chunk_id, ordinal, span_start, span_end, heading_path, text) \
                             VALUES (?, ?, 1, ?, ?, ?, ?, ?, ?)",
                        )
                        .bind(person_id).bind(sid).bind(chunk_id).bind(*ordinal as i64)
                        .bind(*span_start as i64).bind(*span_end as i64).bind(heading_path).bind(chunk_text)
                        .execute(pool).await?;
                        sqlx::query(
                            "INSERT INTO knowledge_fts (text, person_id, source_id, source_revision, chunk_id) VALUES (?, ?, ?, 1, ?)",
                        )
                        .bind(chunk_text).bind(person_id).bind(sid).bind(chunk_id)
                        .execute(pool).await?;
                    }
                }
            }
            Some(("documents", d)) => {
                let rel = e.meta["rel_path"].as_str().unwrap_or("restored");
                let rev = e.meta["revision"].as_i64().unwrap_or(1);
                let now = ids::now_iso();
                // 活表/软删行统一复活：current_revision 对齐树快照（回滚↔前进双向安全）
                sqlx::query(
                    "INSERT INTO documents (person_id, document_id, grant_id, rel_path, current_revision, status) \
                     VALUES (?, ?, '-restored-', ?, ?, 'active') \
                     ON CONFLICT(person_id, document_id) DO UPDATE SET \
                     status='active', current_revision=excluded.current_revision, rel_path=excluded.rel_path",
                )
                .bind(person_id).bind(d).bind(rel).bind(rev)
                .execute(pool).await?;
                // 重解析内容重建解析块对象与 blocks_hash（包内不含解析块对象，
                // 修复导入后 blocks_hash 为空导致 doc show/patch/eval 恐慌的缺陷）
                let content_bytes = crate::adapters::objects::read_object(ws_root, &e.hash).await?;
                let content_text = String::from_utf8_lossy(&content_bytes).to_string();
                let doc_blocks = if rel.ends_with(".md") {
                    crate::services::parser::parse_markdown(&content_text)?
                } else {
                    crate::services::parser::parse_txt(&content_text)?
                };
                let blocks_json = serde_json::to_string(&doc_blocks)?;
                let blocks_hash = crate::adapters::objects::put_object(
                    ws_root,
                    pool,
                    blocks_json.as_bytes(),
                    "application/json",
                    "import_blocks",
                )
                .await?;
                sqlx::query(
                    "INSERT OR IGNORE INTO document_revisions (person_id, document_id, revision, content_hash, blocks_hash, parse_version, origin, base_revision, created_at) \
                     VALUES (?, ?, ?, ?, ?, ?, 'import', NULL, ?)",
                )
                .bind(person_id).bind(d).bind(rev).bind(&e.hash)
                .bind(&blocks_hash)
                .bind(crate::services::parser::MD_PARSE_VERSION)
                .bind(&now)
                .execute(pool).await?;
            }
            Some(("memories", m)) => {
                let exists: Option<(String,)> = sqlx::query_as(
                    "SELECT memory_id FROM memories WHERE person_id=? AND memory_id=?",
                )
                .bind(person_id)
                .bind(m)
                .fetch_optional(pool)
                .await?;
                if exists.is_none() {
                    let bytes = crate::adapters::objects::read_object(ws_root, &e.hash).await?;
                    let content = String::from_utf8_lossy(&bytes).to_string();
                    let now = ids::now_iso();
                    sqlx::query(
                        "INSERT INTO memories (person_id, memory_id, content, category, source_refs, status, effective_from, created_at) \
                         VALUES (?, ?, ?, ?, '[]', 'active', ?, ?)",
                    )
                    .bind(person_id).bind(m).bind(&content)
                    .bind(e.meta["category"].as_str().unwrap_or("fact"))
                    .bind(&now).bind(&now)
                    .execute(pool).await?;
                }
            }
            Some(("persona", rid)) => {
                // 人格契约恢复：写契约文件 + persona_revisions 行（幂等）
                let bytes = crate::adapters::objects::read_object(ws_root, &e.hash).await?;
                let content = String::from_utf8_lossy(&bytes).to_string();
                let dir = ws_root.join("people").join(person_id).join("persona");
                std::fs::create_dir_all(&dir)?;
                let file = dir.join(format!("{rid}.md"));
                if !file.exists() {
                    std::fs::write(&file, &content)?;
                }
                let exists: Option<(String,)> = sqlx::query_as(
                    "SELECT revision_id FROM persona_revisions WHERE person_id=? AND revision_id=?",
                )
                .bind(person_id)
                .bind(rid)
                .fetch_optional(pool)
                .await?;
                if exists.is_none() {
                    let status = e.meta["status"].as_str().unwrap_or("draft").to_string();
                    let created_at = e.meta["created_at"]
                        .as_str()
                        .map(|s| s.to_string())
                        .unwrap_or_else(ids::now_iso);
                    let published_at = e.meta["published_at"].as_str().map(|s| s.to_string());
                    // 同时刻仅一份 published：先降级旧的，再按快照状态落行
                    if status == "published" {
                        sqlx::query(
                            "UPDATE persona_revisions SET status='draft', published_at=NULL \
                             WHERE person_id=? AND status='published'",
                        )
                        .bind(person_id)
                        .execute(pool)
                        .await?;
                    }
                    sqlx::query(
                        "INSERT INTO persona_revisions (person_id, revision_id, status, parent_revision_id, file_path, created_at, published_at) \
                         VALUES (?, ?, ?, NULL, ?, ?, ?)",
                    )
                    .bind(person_id)
                    .bind(rid)
                    .bind(&status)
                    .bind(file.display().to_string())
                    .bind(&created_at)
                    .bind(published_at)
                    .execute(pool)
                    .await?;
                }
            }
            Some(("presentation", channel)) => {
                let binding = e.meta.to_string();
                let now = ids::now_iso();
                sqlx::query(
                    "INSERT INTO presentations (person_id, revision_id, channel, binding, config_hash, status, updated_at) \
                     VALUES (?, 'live', ?, ?, ?, 'ready', ?) \
                     ON CONFLICT(person_id, revision_id, channel) DO UPDATE SET \
                     binding=excluded.binding, config_hash=excluded.config_hash, updated_at=excluded.updated_at",
                )
                .bind(person_id).bind(channel).bind(&binding)
                .bind(ids::sha256_hex(binding.as_bytes()))
                .bind(&now)
                .execute(pool).await?;
            }
            Some(("skills", s)) => {
                let exists: Option<(String,)> =
                    sqlx::query_as("SELECT skill_id FROM skills WHERE person_id=? AND skill_id=?")
                        .bind(person_id)
                        .bind(s)
                        .fetch_optional(pool)
                        .await?;
                if exists.is_none() {
                    let now = ids::now_iso();
                    sqlx::query(
                        "INSERT INTO skills (person_id, skill_id, name, goal, state, created_at, updated_at) \
                         VALUES (?, ?, ?, ?, ?, ?, ?)",
                    )
                    .bind(person_id).bind(s)
                    .bind(e.meta["name"].as_str().unwrap_or("restored"))
                    .bind(e.meta["goal"].as_str().unwrap_or(""))
                    .bind(e.meta["state"].as_str().unwrap_or("learning"))
                    .bind(&now).bind(&now)
                    .execute(pool).await?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// revert（§5.2）：恢复历史树到活表 → 创建新提交（不删历史）。
pub async fn revert(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
    branch: &str,
    target_commit: &str,
) -> Result<String> {
    let (tree_hash,): (String,) =
        sqlx::query_as("SELECT tree_hash FROM commits WHERE commit_id=? AND person_id=?")
            .bind(target_commit)
            .bind(person_id)
            .fetch_optional(pool)
            .await?
            .ok_or_else(|| AipError::Usage(format!("目标提交不存在：{target_commit}")))?;
    let entries = timeline::tree_entries(pool, ws_root, &tree_hash).await?;
    restore_tree(pool, ws_root, person_id, &entries).await?;
    timeline::commit(
        pool,
        ws_root,
        person_id,
        branch,
        &format!("revert to {target_commit}"),
        "user",
    )
    .await
}

/// merge（§5.4/D6 路径选边）：共同祖先 → 三方合并 → 冲突须逐条裁决；
/// 裁决表：path → ours|theirs。冲突未裁决完不能提交。
pub async fn merge(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
    branch: &str,
    source_branch: &str,
    decisions: &std::collections::HashMap<String, String>,
) -> Result<(String, Vec<(String, String)>)> {
    let ours_head = timeline::head(pool, person_id, branch)
        .await?
        .ok_or_else(|| AipError::Usage("当前分支无提交".into()))?;
    let theirs_head = timeline::head(pool, person_id, source_branch)
        .await?
        .ok_or_else(|| AipError::Usage(format!("分支无提交：{source_branch}")))?;
    let base = timeline::common_ancestor(pool, &ours_head, &theirs_head).await?;
    let mut base_tree: Option<Vec<TreeEntry>> = None;
    if let Some(c) = base.as_ref() {
        let (th,): (String,) = sqlx::query_as("SELECT tree_hash FROM commits WHERE commit_id=?")
            .bind(c)
            .fetch_optional(pool)
            .await?
            .ok_or_else(|| AipError::Usage(format!("提交不存在：{c}")))?;
        base_tree = Some(timeline::tree_entries(pool, ws_root, &th).await?);
    }
    let empty = Vec::new();
    let (th_ours,): (String,) = sqlx::query_as("SELECT tree_hash FROM commits WHERE commit_id=?")
        .bind(&ours_head)
        .fetch_one(pool)
        .await?;
    let (th_theirs,): (String,) = sqlx::query_as("SELECT tree_hash FROM commits WHERE commit_id=?")
        .bind(&theirs_head)
        .fetch_one(pool)
        .await?;
    let ours = timeline::tree_entries(pool, ws_root, &th_ours).await?;
    let theirs = timeline::tree_entries(pool, ws_root, &th_theirs).await?;
    let (mut merged, mut conflicts) =
        timeline::merge_trees(base_tree.as_deref().unwrap_or(&empty), &ours, &theirs);

    // 应用裁决：冲突路径按 decisions 选边
    conflicts.retain(|(path, _)| {
        match decisions.get(path).map(|s| s.as_str()) {
            Some("ours") => {
                if let Some(e) = ours.iter().find(|e| &e.path == path) {
                    merged.push(e.clone());
                }
                false
            }
            Some("theirs") => {
                if let Some(e) = theirs.iter().find(|e| &e.path == path) {
                    merged.push(e.clone());
                }
                false
            }
            _ => true, // 未裁决保留冲突
        }
    });
    if !conflicts.is_empty() {
        return Ok((String::new(), conflicts));
    }
    merged.sort_by(|a, b| a.path.cmp(&b.path));
    // 合并树落活表 + 双父提交
    restore_tree(pool, ws_root, person_id, &merged).await?;
    let commit_id = timeline::commit_merge(
        pool,
        ws_root,
        person_id,
        branch,
        &theirs_head,
        &format!("merge {source_branch} into {branch}"),
    )
    .await?;
    Ok((commit_id, conflicts))
}
