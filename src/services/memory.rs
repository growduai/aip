//! 记忆服务（detailed-design §3.6、决策 D14）：
//! 模型只能提议候选；写入长期记忆必须人工裁决；未审核候选不进上下文。
//! rule 类候选接受前必须过回归门（§9.4，由编排层执行）。

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::error::{Result, VpeopleError};
use crate::ids;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryCandidate {
    pub candidate_id: String,
    pub person_id: String,
    pub content: String,
    pub category: String,
    pub source_refs: serde_json::Value,
    pub status: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Memory {
    pub memory_id: String,
    pub content: String,
    pub category: String,
    pub status: String,
    pub effective_until: Option<String>,
}

pub const CATEGORIES: &[&str] = &["fact", "preference", "rule"];

/// 模型提议候选（唯一入口；来源引用必填，§3.8 不变量）。
pub async fn propose(
    pool: &SqlitePool,
    person_id: &str,
    content: &str,
    category: &str,
    source_refs: serde_json::Value,
) -> Result<MemoryCandidate> {
    if content.trim().is_empty() {
        return Err(VpeopleError::Usage("候选内容不能为空".into()));
    }
    if !CATEGORIES.contains(&category) {
        return Err(VpeopleError::Usage(format!(
            "未知类别 {category}（支持：{}）",
            CATEGORIES.join(",")
        )));
    }
    if source_refs.as_array().map_or(true, |a| a.is_empty()) {
        return Err(VpeopleError::Usage(
            "候选必须带来源引用 source_refs（无可追溯来源的候选不能创建）".into(),
        ));
    }
    // 去重：同内容同类别不重复创建（§9.2）
    let dup: Option<(String,)> = sqlx::query_as(
        "SELECT candidate_id FROM memory_candidates WHERE person_id=? AND content=? AND category=? AND status='pending'",
    )
    .bind(person_id)
    .bind(content.trim())
    .bind(category)
    .fetch_optional(pool)
    .await?;
    if dup.is_some() {
        return Err(VpeopleError::Usage(
            "相同候选已存在（pending），不重复创建".into(),
        ));
    }
    let c = MemoryCandidate {
        candidate_id: ids::new_id(),
        person_id: person_id.to_string(),
        content: content.trim().to_string(),
        category: category.to_string(),
        source_refs,
        status: "pending".into(),
        created_at: ids::now_iso(),
    };
    sqlx::query(
        "INSERT INTO memory_candidates (person_id, candidate_id, content, category, source_refs, status, created_at) \
         VALUES (?, ?, ?, ?, ?, 'pending', ?)",
    )
    .bind(person_id)
    .bind(&c.candidate_id)
    .bind(&c.content)
    .bind(&c.category)
    .bind(c.source_refs.to_string())
    .bind(&c.created_at)
    .execute(pool)
    .await?;
    crate::services::audit::record(
        pool,
        None,
        Some(person_id),
        "model",
        "memory.proposed",
        serde_json::json!({"candidate_id": c.candidate_id, "category": c.category}),
    )
    .await?;
    Ok(c)
}

pub async fn list_pending(pool: &SqlitePool, person_id: &str) -> Result<Vec<MemoryCandidate>> {
    let rows: Vec<(String, String, String, String, String)> = sqlx::query_as(
        "SELECT candidate_id, content, category, source_refs, created_at FROM memory_candidates \
         WHERE person_id=? AND status='pending' ORDER BY created_at",
    )
    .bind(person_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(candidate_id, content, category, source_refs, created_at)| MemoryCandidate {
                candidate_id,
                person_id: person_id.to_string(),
                content,
                category,
                source_refs: serde_json::from_str(&source_refs).unwrap_or_default(),
                status: "pending".into(),
                created_at,
            },
        )
        .collect())
}

/// 接受：候选 → active 记忆。rule 类由编排层在调用前先过回归门（§9.4）。
pub async fn accept(
    pool: &SqlitePool,
    person_id: &str,
    candidate_id: &str,
    effective_until: Option<&str>,
) -> Result<String> {
    let (content, category, source_refs): (String, String, String) = sqlx::query_as(
        "SELECT content, category, source_refs FROM memory_candidates WHERE person_id=? AND candidate_id=? AND status='pending'",
    )
    .bind(person_id)
    .bind(candidate_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| VpeopleError::Usage(format!("候选不存在或已裁决：{candidate_id}")))?;
    let now = ids::now_iso();
    let memory_id = ids::new_id();
    sqlx::query(
        "INSERT INTO memories (person_id, memory_id, content, category, source_refs, status, effective_from, effective_until, created_at) \
         VALUES (?, ?, ?, ?, ?, 'active', ?, ?, ?)",
    )
    .bind(person_id)
    .bind(&memory_id)
    .bind(&content)
    .bind(&category)
    .bind(&source_refs)
    .bind(&now)
    .bind(effective_until)
    .bind(&now)
    .execute(pool)
    .await?;
    sqlx::query("UPDATE memory_candidates SET status='accepted', decided_by='user', decided_at=? WHERE person_id=? AND candidate_id=?")
        .bind(&now)
        .bind(person_id)
        .bind(candidate_id)
        .execute(pool)
        .await?;
    crate::services::audit::record(
        pool, None, Some(person_id), "user", "memory.reviewed",
        serde_json::json!({"candidate_id": candidate_id, "memory_id": memory_id, "decision": "accept"}),
    )
    .await?;
    Ok(memory_id)
}

pub async fn edit(
    pool: &SqlitePool,
    person_id: &str,
    candidate_id: &str,
    new_content: &str,
) -> Result<()> {
    let res = sqlx::query("UPDATE memory_candidates SET content=?, status='edited', decided_by='user', decided_at=? WHERE person_id=? AND candidate_id=? AND status='pending'")
        .bind(new_content.trim())
        .bind(ids::now_iso())
        .bind(person_id)
        .bind(candidate_id)
        .execute(pool)
        .await?;
    if res.rows_affected() == 0 {
        return Err(VpeopleError::Usage(format!(
            "候选不存在或已裁决：{candidate_id}"
        )));
    }
    Ok(())
}

pub async fn reject(
    pool: &SqlitePool,
    person_id: &str,
    candidate_id: &str,
    reason: &str,
) -> Result<()> {
    let res = sqlx::query("UPDATE memory_candidates SET status='rejected', decided_by='user', decided_at=? WHERE person_id=? AND candidate_id=? AND status='pending'")
        .bind(ids::now_iso())
        .bind(person_id)
        .bind(candidate_id)
        .execute(pool)
        .await?;
    if res.rows_affected() == 0 {
        return Err(VpeopleError::Usage(format!(
            "候选不存在或已裁决：{candidate_id}"
        )));
    }
    crate::services::audit::record(
        pool,
        None,
        Some(person_id),
        "user",
        "memory.reviewed",
        serde_json::json!({"candidate_id": candidate_id, "decision": "reject", "reason": reason}),
    )
    .await?;
    Ok(())
}

/// 过期：active 记忆按内容前缀匹配（或按 memory_id）转 expired。
pub async fn expire(pool: &SqlitePool, person_id: &str, memory_id: &str) -> Result<()> {
    let res = sqlx::query("UPDATE memories SET status='expired' WHERE person_id=? AND memory_id=? AND status='active'")
        .bind(person_id)
        .bind(memory_id)
        .execute(pool)
        .await?;
    if res.rows_affected() == 0 {
        return Err(VpeopleError::Usage(format!(
            "记忆不存在或非 active：{memory_id}"
        )));
    }
    crate::services::audit::record(
        pool,
        None,
        Some(person_id),
        "user",
        "memory.expired",
        serde_json::json!({"memory_id": memory_id}),
    )
    .await?;
    Ok(())
}

/// 上下文装配用（§6.2 段 5）：active 且未过期；rule 类优先，临近过期先丢。
pub async fn active_for_context(
    pool: &SqlitePool,
    person_id: &str,
    limit: i64,
) -> Result<Vec<Memory>> {
    let rows: Vec<(String, String, String, String, Option<String>)> = sqlx::query_as(
        "SELECT memory_id, content, category, status, effective_until FROM memories \
         WHERE person_id=? AND status='active' \
           AND (effective_until IS NULL OR effective_until > ?) \
         ORDER BY CASE category WHEN 'rule' THEN 0 ELSE 1 END, effective_until IS NULL DESC, effective_until \
         LIMIT ?",
    )
    .bind(person_id)
    .bind(ids::now_iso())
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(memory_id, content, category, status, effective_until)| Memory {
                memory_id,
                content,
                category,
                status,
                effective_until,
            },
        )
        .collect())
}

/// 待审规则候选数（评测指标用）。
pub async fn pending_count(pool: &SqlitePool, person_id: &str) -> Result<u64> {
    let r: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM memory_candidates WHERE person_id=? AND status='pending'",
    )
    .bind(person_id)
    .fetch_one(pool)
    .await?;
    Ok(r.0 as u64)
}
