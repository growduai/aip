//! 时间线内核（detailed-design §5）：自有 manifest DAG（决策 D1）。
//! tree = 内容寻址 JSON 清单对象；commit_id = 规范序列化哈希；
//! 提交不可变；分支/标签是引用；合并按路径粒度选边（决策 D6）。

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::adapters::objects;
use crate::error::{AipError, Result};
use crate::ids;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TreeEntry {
    pub path: String,
    pub kind: String, // meta | asset | doc_ref
    pub hash: String,
    pub size: i64,
    /// 恢复所需的元数据（design §5.1 的细化扩展）
    #[serde(default)]
    pub meta: serde_json::Value,
}

#[derive(Debug, Serialize)]
pub struct CommitSummary {
    pub commit_id: String,
    pub tree_hash: String,
    pub message: String,
    pub author: String,
    pub committed_at: String,
    pub parents: Vec<String>,
}

pub const UNCOMMITTED: &str = "uncommitted";

/// 从活表构建树清单（快照语义：knowledge/documents/memories/skills）。
pub async fn build_tree(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
) -> Result<(Vec<TreeEntry>, String)> {
    let mut entries: Vec<TreeEntry> = Vec::new();
    // 知识源（doc_ref）
    let ks: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT source_id, original_hash, rel_path, media_type FROM knowledge_sources WHERE person_id=?",
    )
    .bind(person_id)
    .fetch_all(pool)
    .await?;
    for (source_id, hash, rel_path, media_type) in ks {
        let size: (i64,) = sqlx::query_as("SELECT size FROM objects WHERE object_hash=?")
            .bind(&hash)
            .fetch_one(pool)
            .await?;
        entries.push(TreeEntry {
            path: format!("knowledge/{source_id}"),
            kind: "doc_ref".into(),
            hash,
            size: size.0,
            meta: serde_json::json!({"rel_path": rel_path, "media_type": media_type}),
        });
    }
    // 文档当前 revision（doc_ref）
    let docs: Vec<(String, String, i64, String)> = sqlx::query_as(
        "SELECT d.document_id, d.rel_path, d.current_revision, r.content_hash \
         FROM documents d JOIN document_revisions r \
           ON r.person_id=d.person_id AND r.document_id=d.document_id AND r.revision=d.current_revision \
         WHERE d.person_id=? AND d.status='active'",
    )
    .bind(person_id)
    .fetch_all(pool)
    .await?;
    for (document_id, rel_path, rev, hash) in docs {
        let size: (i64,) = sqlx::query_as("SELECT size FROM objects WHERE object_hash=?")
            .bind(&hash)
            .fetch_one(pool)
            .await?;
        entries.push(TreeEntry {
            path: format!("documents/{document_id}"),
            kind: "doc_ref".into(),
            hash,
            size: size.0,
            meta: serde_json::json!({"rel_path": rel_path, "revision": rev}),
        });
    }
    // 活跃记忆（meta；内容快照入对象）
    let mems: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT memory_id, content, category FROM memories WHERE person_id=? AND status='active'",
    )
    .bind(person_id)
    .fetch_all(pool)
    .await?;
    for (memory_id, content, category) in mems {
        let hash = objects::put_object(
            ws_root,
            pool,
            content.as_bytes(),
            "text/plain",
            "memory_snapshot",
        )
        .await?;
        entries.push(TreeEntry {
            path: format!("memories/{memory_id}"),
            kind: "meta".into(),
            hash,
            size: content.len() as i64,
            meta: serde_json::json!({"category": category}),
        });
    }
    // 技能状态（meta）
    let skills: Vec<(String, String, String, String)> =
        sqlx::query_as("SELECT skill_id, name, goal, state FROM skills WHERE person_id=?")
            .bind(person_id)
            .fetch_all(pool)
            .await?;
    for (skill_id, name, goal, state) in skills {
        let meta = serde_json::json!({"name": name, "goal": goal, "state": state});
        let hash = objects::put_object(
            ws_root,
            pool,
            meta.to_string().as_bytes(),
            "application/json",
            "skill_snapshot",
        )
        .await?;
        entries.push(TreeEntry {
            path: format!("skills/{skill_id}"),
            kind: "meta".into(),
            hash,
            size: meta.to_string().len() as i64,
            meta,
        });
    }
    // 人格契约修订（§3.2：契约文件随树快照；修复导出不含 persona 的迁移缺口）
    let personas: Vec<(String, String, String, Option<String>, String)> = sqlx::query_as(
        "SELECT revision_id, status, created_at, published_at, file_path \
         FROM persona_revisions WHERE person_id=?",
    )
    .bind(person_id)
    .fetch_all(pool)
    .await?;
    for (revision_id, status, created_at, published_at, file_path) in personas {
        let content = std::fs::read_to_string(&file_path)
            .map_err(|_| AipError::Usage(format!("人格修订文件丢失：{file_path}")))?;
        let hash = objects::put_object(
            ws_root,
            pool,
            content.as_bytes(),
            "text/markdown",
            "persona_revision",
        )
        .await?;
        entries.push(TreeEntry {
            path: format!("persona/{revision_id}"),
            kind: "meta".into(),
            hash,
            size: content.len() as i64,
            meta: serde_json::json!({
                "status": status,
                "created_at": created_at,
                "published_at": published_at,
            }),
        });
    }
    // 表现配置绑定（§3.4：绑定随 Person 提交版本化）
    let pres: Vec<(String, String)> = sqlx::query_as(
        "SELECT channel, binding FROM presentations WHERE person_id=? AND revision_id='live'",
    )
    .bind(person_id)
    .fetch_all(pool)
    .await?;
    for (channel, binding) in pres {
        let hash = objects::put_object(
            ws_root,
            pool,
            binding.as_bytes(),
            "application/json",
            "presentation",
        )
        .await?;
        entries.push(TreeEntry {
            path: format!("presentation/{channel}"),
            kind: "meta".into(),
            hash,
            size: binding.len() as i64,
            meta: serde_json::from_str(&binding).unwrap_or(serde_json::json!({})),
        });
    }
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    let tree = serde_json::json!({"schema_version": 1, "entries": entries});
    let tree_hash = objects::put_object(
        ws_root,
        pool,
        tree.to_string().as_bytes(),
        "application/json",
        "tree",
    )
    .await?;
    Ok((entries, tree_hash))
}

pub async fn tree_entries(
    _pool: &SqlitePool,
    ws_root: &Path,
    tree_hash: &str,
) -> Result<Vec<TreeEntry>> {
    let bytes = objects::read_object(ws_root, tree_hash).await?;
    let v: serde_json::Value = serde_json::from_slice(&bytes)?;
    Ok(serde_json::from_value(v["entries"].clone())?)
}

fn commit_id_of(
    tree_hash: &str,
    parents: &[String],
    author: &str,
    at: &str,
    message: &str,
    changes_digest: &str,
) -> String {
    let canon = format!(
        "{tree_hash}\u{1}{}\u{1}{author}\u{1}{at}\u{1}{message}\u{1}{changes_digest}",
        parents.join("\u{2}")
    );
    format!("sha256:{}", ids::sha256_hex(canon.as_bytes()))
}

/// 提交：构建树 → change_set 相对当前分支头 → 新提交 → 移分支头。
pub async fn commit(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
    branch: &str,
    message: &str,
    author: &str,
) -> Result<String> {
    let (entries, tree_hash) = build_tree(pool, ws_root, person_id).await?;
    let parent: Option<(String, String)> = sqlx::query_as(
        "SELECT commit_id, tree_hash FROM commits WHERE commit_id = \
         (SELECT head_commit_id FROM branches WHERE person_id=? AND name=?)",
    )
    .bind(person_id)
    .bind(branch)
    .fetch_optional(pool)
    .await?;
    let changes: Vec<(String, &'static str, Option<String>, String)> = match &parent {
        Some((_, old_tree)) => {
            let old = tree_entries(pool, ws_root, old_tree).await?;
            diff_trees(&old, &entries)
                .into_iter()
                .map(|(p, k, o, n)| (p, k, o, n.unwrap_or_default()))
                .collect()
        }
        None => entries
            .iter()
            .map(|e| (e.path.clone(), "added", None, e.hash.clone()))
            .collect(),
    };
    let now = ids::now_iso();
    let parents: Vec<String> = parent
        .as_ref()
        .map(|(c, _)| vec![c.clone()])
        .unwrap_or_default();
    let changes_digest = ids::sha256_hex(
        changes
            .iter()
            .map(|(p, k, o, n)| format!("{p}:{k}:{o:?}:{n}"))
            .collect::<Vec<_>>()
            .join("|")
            .as_bytes(),
    );
    let commit_id = commit_id_of(&tree_hash, &parents, author, &now, message, &changes_digest);
    sqlx::query(
        "INSERT INTO commits (commit_id, person_id, tree_hash, message, author, committed_at) \
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(&commit_id)
    .bind(person_id)
    .bind(&tree_hash)
    .bind(message)
    .bind(author)
    .bind(&now)
    .execute(pool)
    .await?;
    for (i, p) in parents.iter().enumerate() {
        sqlx::query("INSERT INTO commit_parents (commit_id, ordinal, parent_id) VALUES (?, ?, ?)")
            .bind(&commit_id)
            .bind(i as i64)
            .bind(p)
            .execute(pool)
            .await?;
    }
    for (path, kind, old, new) in &changes {
        sqlx::query("INSERT INTO commit_changes (commit_id, path, change_kind, old_hash, new_hash) VALUES (?, ?, ?, ?, ?)")
            .bind(&commit_id)
            .bind(path)
            .bind(kind)
            .bind(old)
            .bind(new)
            .execute(pool)
            .await?;
    }
    match parent {
        Some((p, _)) => {
            sqlx::query(
                "UPDATE branches SET head_commit_id=?, updated_at=? WHERE person_id=? AND name=?",
            )
            .bind(&commit_id)
            .bind(&now)
            .bind(person_id)
            .bind(branch)
            .execute(pool)
            .await?;
            let _ = p;
        }
        None => {
            sqlx::query("INSERT INTO branches (person_id, name, head_commit_id, updated_at) VALUES (?, ?, ?, ?)")
                .bind(person_id)
                .bind(branch)
                .bind(&commit_id)
                .bind(&now)
                .execute(pool)
                .await?;
        }
    }
    crate::services::audit::record(
        pool,
        None,
        Some(person_id),
        "user",
        "commit.created",
        serde_json::json!({"commit_id": commit_id, "branch": branch, "changes": changes.len()}),
    )
    .await?;
    Ok(commit_id)
}

/// 路径级差异（§5.3/D6：meta 附键集合差仅展示；此处返回哈希级变更）。
pub fn diff_trees(
    a: &[TreeEntry],
    b: &[TreeEntry],
) -> Vec<(String, &'static str, Option<String>, Option<String>)> {
    use std::collections::HashMap;
    let ma: HashMap<&str, &TreeEntry> = a.iter().map(|e| (e.path.as_str(), e)).collect();
    let mb: HashMap<&str, &TreeEntry> = b.iter().map(|e| (e.path.as_str(), e)).collect();
    let mut out = Vec::new();
    for (p, e) in &ma {
        match mb.get(p) {
            None => out.push(((*p).to_string(), "removed", Some(e.hash.clone()), None)),
            Some(o) if o.hash != e.hash => out.push((
                (*p).to_string(),
                "modified",
                Some(e.hash.clone()),
                Some(o.hash.clone()),
            )),
            _ => {}
        }
    }
    for (p, e) in &mb {
        if !ma.contains_key(p) {
            out.push(((*p).to_string(), "added", None, Some(e.hash.clone())));
        }
    }
    out.sort();
    out
}

pub async fn head(pool: &SqlitePool, person_id: &str, branch: &str) -> Result<Option<String>> {
    let r: Option<(String,)> =
        sqlx::query_as("SELECT head_commit_id FROM branches WHERE person_id=? AND name=?")
            .bind(person_id)
            .bind(branch)
            .fetch_optional(pool)
            .await?;
    Ok(r.map(|x| x.0))
}

/// log：从 head 沿首父回溯。
pub async fn log(pool: &SqlitePool, head_commit: &str, limit: i64) -> Result<Vec<CommitSummary>> {
    let mut out = Vec::new();
    let mut cur = head_commit.to_string();
    while out.len() < limit as usize {
        let row: Option<(String, String, String, String, String)> = sqlx::query_as(
            "SELECT commit_id, tree_hash, message, author, committed_at FROM commits WHERE commit_id=?",
        )
        .bind(&cur)
        .fetch_optional(pool)
        .await?;
        let Some((commit_id, tree_hash, message, author, committed_at)) = row else {
            break;
        };
        let parents: Vec<(String,)> = sqlx::query_as(
            "SELECT parent_id FROM commit_parents WHERE commit_id=? ORDER BY ordinal",
        )
        .bind(&commit_id)
        .fetch_all(pool)
        .await?;
        let parent_ids: Vec<String> = parents.iter().map(|p| p.0.clone()).collect();
        out.push(CommitSummary {
            commit_id: commit_id.clone(),
            tree_hash,
            message,
            author,
            committed_at,
            parents: parent_ids.clone(),
        });
        match parent_ids.first() {
            Some(p) => cur = p.clone(),
            None => break,
        }
    }
    Ok(out)
}

pub async fn branch_create(
    pool: &SqlitePool,
    person_id: &str,
    name: &str,
    from: Option<&str>,
) -> Result<String> {
    let head_commit = match from {
        Some(c) => c.to_string(),
        None => {
            // 从当前分支头分叉
            let cur: (String,) =
                sqlx::query_as("SELECT current_branch FROM people WHERE person_id=?")
                    .bind(person_id)
                    .fetch_one(pool)
                    .await?;
            head(pool, person_id, &cur.0)
                .await?
                .ok_or_else(|| AipError::Usage("当前分支无提交；先 aip person commit".into()))?
        }
    };
    let exists: Option<(String,)> =
        sqlx::query_as("SELECT name FROM branches WHERE person_id=? AND name=?")
            .bind(person_id)
            .bind(name)
            .fetch_optional(pool)
            .await?;
    if exists.is_some() {
        return Err(AipError::BranchExists(name.to_string()));
    }
    sqlx::query(
        "INSERT INTO branches (person_id, name, head_commit_id, updated_at) VALUES (?, ?, ?, ?)",
    )
    .bind(person_id)
    .bind(name)
    .bind(&head_commit)
    .bind(ids::now_iso())
    .execute(pool)
    .await?;
    crate::services::audit::record(
        pool,
        None,
        Some(person_id),
        "user",
        "branch.created",
        serde_json::json!({"branch": name, "from": head_commit}),
    )
    .await?;
    Ok(head_commit)
}

/// checkout：只切换 current_branch 引用（§5.2；不重排活表）。
pub async fn checkout(pool: &SqlitePool, person_id: &str, branch: &str) -> Result<()> {
    let exists: Option<(String,)> =
        sqlx::query_as("SELECT name FROM branches WHERE person_id=? AND name=?")
            .bind(person_id)
            .bind(branch)
            .fetch_optional(pool)
            .await?;
    if exists.is_none() {
        return Err(AipError::Usage(format!("分支不存在：{branch}")));
    }
    sqlx::query("UPDATE people SET current_branch=?, updated_at=? WHERE person_id=?")
        .bind(branch)
        .bind(ids::now_iso())
        .bind(person_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn tag(pool: &SqlitePool, person_id: &str, name: &str, commit_id: &str) -> Result<()> {
    let exists: Option<(String,)> =
        sqlx::query_as("SELECT name FROM tags WHERE person_id=? AND name=?")
            .bind(person_id)
            .bind(name)
            .fetch_optional(pool)
            .await?;
    if exists.is_some() {
        return Err(AipError::TagExists(name.to_string()));
    }
    sqlx::query("INSERT INTO tags (person_id, name, commit_id, message, created_at) VALUES (?, ?, ?, '', ?)")
        .bind(person_id)
        .bind(name)
        .bind(commit_id)
        .bind(ids::now_iso())
        .execute(pool)
        .await?;
    Ok(())
}

/// fsck（§5.5）：parents 存在、tree 可解析、entries 哈希有对象。
pub async fn fsck(pool: &SqlitePool, ws_root: &Path, person_id: &str) -> Result<Vec<String>> {
    let mut problems = Vec::new();
    let commits: Vec<(String, String)> =
        sqlx::query_as("SELECT commit_id, tree_hash FROM commits WHERE person_id=?")
            .bind(person_id)
            .fetch_all(pool)
            .await?;
    for (commit_id, tree_hash) in &commits {
        let parents: Vec<(String,)> =
            sqlx::query_as("SELECT parent_id FROM commit_parents WHERE commit_id=?")
                .bind(commit_id)
                .fetch_all(pool)
                .await?;
        for (p,) in parents {
            if !commits.iter().any(|(c, _)| *c == p) {
                problems.push(format!("提交 {commit_id} 的父 {p} 不存在"));
            }
        }
        match tree_entries(pool, ws_root, tree_hash).await {
            Ok(entries) => {
                for e in entries {
                    let exists: Option<(String,)> =
                        sqlx::query_as("SELECT object_hash FROM objects WHERE object_hash=?")
                            .bind(&e.hash)
                            .fetch_optional(pool)
                            .await?;
                    if exists.is_none() {
                        problems.push(format!("提交 {commit_id} 条目 {} 的对象缺失", e.path));
                    }
                }
            }
            Err(e) => problems.push(format!("提交 {commit_id} 树不可解析：{e}")),
        }
    }
    Ok(problems)
}

use std::path::Path;

/// 共同祖先（§5.4）：BFS 两 head 祖先集，取距离和最小者。
pub async fn common_ancestor(pool: &SqlitePool, a: &str, b: &str) -> Result<Option<String>> {
    let set_a = ancestors_walk(pool, a).await?;
    let set_b = ancestors_walk(pool, b).await?;
    let mut best: Option<(String, usize)> = None;
    for (c, da) in &set_a {
        if let Some(db) = set_b.get(c) {
            let total = da + db;
            if best.as_ref().is_none_or(|(_, t)| total < *t) {
                best = Some((c.clone(), total));
            }
        }
    }
    Ok(best.map(|(c, _)| c))
}

async fn ancestors_walk(
    pool: &SqlitePool,
    start: &str,
) -> Result<std::collections::HashMap<String, usize>> {
    let mut dist = std::collections::HashMap::new();
    let mut queue = std::collections::VecDeque::new();
    dist.insert(start.to_string(), 0);
    queue.push_back((start.to_string(), 0usize));
    while let Some((c, d)) = queue.pop_front() {
        let parents: Vec<(String,)> =
            sqlx::query_as("SELECT parent_id FROM commit_parents WHERE commit_id=?")
                .bind(&c)
                .fetch_all(pool)
                .await?;
        for (p,) in parents {
            if !dist.contains_key(&p) {
                dist.insert(p.clone(), d + 1);
                queue.push_back((p, d + 1));
            }
        }
    }
    Ok(dist)
}

/// 三方合并（D6 路径粒度选边）：返回合并树 + 冲突清单（须人工裁决）。
pub fn merge_trees(
    base: &[TreeEntry],
    ours: &[TreeEntry],
    theirs: &[TreeEntry],
) -> (Vec<TreeEntry>, Vec<(String, String)>) {
    use std::collections::HashMap;
    fn idx_of(v: &[TreeEntry]) -> HashMap<&str, &TreeEntry> {
        v.iter().map(|e| (e.path.as_str(), e)).collect()
    }
    let (ib, io, it) = (idx_of(base), idx_of(ours), idx_of(theirs));
    let mut merged: Vec<TreeEntry> = Vec::new();
    let mut conflicts: Vec<(String, String)> = Vec::new();
    let mut paths: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    paths.extend(ib.keys().chain(io.keys()).chain(it.keys()).copied());
    for p in paths {
        let b = ib.get(p).map(|e| e.hash.as_str());
        let o = io.get(p).map(|e| e.hash.as_str());
        let t = it.get(p).map(|e| e.hash.as_str());
        let mut pick = |e: &TreeEntry| merged.push(e.clone());
        match (b, o, t) {
            (b, o, t) if o == t => {
                if let Some(e) = io.get(p) {
                    pick(e);
                }
                let _ = (b, t);
            }
            (_, None, Some(_)) if o == b => {
                pick(it.get(p).unwrap());
            }
            (_, Some(_), None) if t == b => {
                pick(io.get(p).unwrap());
            }
            (_, Some(_), Some(_)) => {
                // 双方都动且不同 → 冲突（媒体/meta 一律选边，D6）
                conflicts.push(((*p).to_string(), "both_changed".into()));
            }
            (_, None, Some(_)) | (_, Some(_), None) => {
                // delete vs modify → 冲突
                conflicts.push(((*p).to_string(), "delete_modify".into()));
            }
            _ => {
                // base 无、一方无、另一方有 = added by one side
                if let Some(e) = io.get(p) {
                    pick(e);
                } else if let Some(e) = it.get(p) {
                    pick(e);
                }
            }
        }
    }
    (merged, conflicts)
}

/// 双父合并提交（评测门由编排层先跑）。
pub async fn commit_merge(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
    branch: &str,
    theirs_head: &str,
    message: &str,
) -> Result<String> {
    // 树已由编排层 restore 完成：直接快照当前活表
    let (_, tree_hash) = build_tree(pool, ws_root, person_id).await?;
    let ours_head = head(pool, person_id, branch)
        .await?
        .ok_or_else(|| AipError::Usage("当前分支无提交".into()))?;
    let now = ids::now_iso();
    let parents = vec![ours_head, theirs_head.to_string()];
    let commit_id = commit_id_of(&tree_hash, &parents, "user", &now, message, "merge");
    sqlx::query(
        "INSERT INTO commits (commit_id, person_id, tree_hash, message, author, committed_at) \
         VALUES (?, ?, ?, ?, 'user', ?)",
    )
    .bind(&commit_id)
    .bind(person_id)
    .bind(&tree_hash)
    .bind(message)
    .bind(&now)
    .execute(pool)
    .await?;
    for (i, p) in parents.iter().enumerate() {
        sqlx::query("INSERT INTO commit_parents (commit_id, ordinal, parent_id) VALUES (?, ?, ?)")
            .bind(&commit_id)
            .bind(i as i64)
            .bind(p)
            .execute(pool)
            .await?;
    }
    sqlx::query("UPDATE branches SET head_commit_id=?, updated_at=? WHERE person_id=? AND name=?")
        .bind(&commit_id)
        .bind(&now)
        .bind(person_id)
        .bind(branch)
        .execute(pool)
        .await?;
    crate::services::audit::record(
        pool,
        None,
        Some(person_id),
        "user",
        "merge.completed",
        serde_json::json!({"commit_id": commit_id, "branch": branch, "theirs": theirs_head}),
    )
    .await?;
    Ok(commit_id)
}
