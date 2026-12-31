//! 记忆服务（detailed-design §3.6、决策 D14）：
//! 模型只能提议候选；写入长期记忆必须人工裁决；未审核候选不进上下文。
//! rule 类候选接受前必须过回归门（§9.4，由编排层执行）。

use sqlx::SqlitePool;

use crate::error::{AipError, Result};
use crate::ids;

pub use aip_domain::records::MemoryCandidate;

pub use aip_domain::records::Memory;

/// 上下文检索单条结果：记忆 + 未解决冲突标记（迭代第 3 轮）。
pub use aip_domain::records::ContextMemory;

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
        return Err(AipError::Usage("候选内容不能为空".into()));
    }
    if !CATEGORIES.contains(&category) {
        return Err(AipError::Usage(format!(
            "未知类别 {category}（支持：{}）",
            CATEGORIES.join(",")
        )));
    }
    if source_refs.as_array().is_none_or(|a| a.is_empty()) {
        return Err(AipError::Usage(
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
        return Err(AipError::Usage(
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
    accept_scoped(pool, person_id, candidate_id, effective_until, false).await
}

pub async fn accept_scoped(
    pool: &SqlitePool,
    person_id: &str,
    candidate_id: &str,
    effective_until: Option<&str>,
    local: bool,
) -> Result<String> {
    let mut tx = pool.begin().await?;
    let (content, category, source_refs): (String, String, String) = sqlx::query_as(
        "SELECT content, category, source_refs FROM memory_candidates WHERE person_id=? AND candidate_id=? AND status='pending'",
    )
    .bind(person_id)
    .bind(candidate_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AipError::Usage(format!("候选不存在或已裁决：{candidate_id}")))?;
    let refs: serde_json::Value = serde_json::from_str(&source_refs)?;
    let scope = if local || refs[0]["source"] == "task.review" {
        let source = &refs[0];
        if source["source"] != "task.review" || category != "preference" {
            return Err(AipError::Usage("仅审核意见可限定原对话".into()));
        }
        let record:Option<(String,String,String,String)>=sqlx::query_as("SELECT w.conversation_id,r.body,r.artifact_kind,r.source_sha256 FROM conversation_work w
           JOIN tasks t USING(task_id) JOIN reviews r USING(task_id) JOIN conversations c USING(conversation_id)
           WHERE t.person_id=? AND c.person_id=t.person_id AND c.status='active' AND w.task_id=? AND w.conversation_id=?
           AND r.revision=? AND r.status='returned' AND r.artifact_sha256=? AND trim(r.note)=?")
           .bind(person_id).bind(source["task"].as_str()).bind(source["conversation"].as_str())
           .bind(source["revision"].as_i64()).bind(source["sha256"].as_str()).bind(&content)
           .fetch_optional(&mut *tx).await?;
        let invalid = || AipError::Conflict("无法核实原对话及审核意见".into());
        let (cid, body, kind, original) = record.ok_or_else(invalid)?;
        if source["sha256"] != ids::sha256_hex(body.as_bytes())
            || (source.get("source_sha256").is_some()
                && (source["source_sha256"] != original || source["artifact_kind"] != kind))
            || source["anchor"]
                != crate::app::work_thread::review_anchor(&body, source["anchor"]["text"].as_str())?
        {
            return Err(invalid());
        }
        if local {
            serde_json::json!({"conversation":cid})
        } else {
            serde_json::json!({})
        }
    } else {
        serde_json::json!({})
    };
    let now = ids::now_iso();
    let memory_id = ids::new_id();
    sqlx::query(
        "INSERT INTO memories (person_id, memory_id, content, category, source_refs, status, effective_from, effective_until, created_at,scope) \
         VALUES (?, ?, ?, ?, ?, 'active', ?, ?, ?, ?)",
    )
    .bind(person_id)
    .bind(&memory_id)
    .bind(&content)
    .bind(&category)
    .bind(&source_refs)
    .bind(&now)
    .bind(effective_until)
    .bind(&now)
    .bind(scope.to_string())
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE memory_candidates SET status='accepted', decided_by='user', decided_at=? WHERE person_id=? AND candidate_id=?")
        .bind(&now)
        .bind(person_id)
        .bind(candidate_id)
        .execute(&mut *tx)
        .await?;
    crate::services::audit::record(
        &mut *tx, None, Some(person_id), "user", "memory.reviewed",
        serde_json::json!({"candidate_id": candidate_id, "memory_id": memory_id, "decision": "accept","scope":scope}),
    )
    .await?;
    tx.commit().await?;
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
        return Err(AipError::Usage(format!(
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
        return Err(AipError::Usage(format!(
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
        return Err(AipError::Usage(format!(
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
    let rows: Vec<(String, String, String, String, Option<String>, String)> = sqlx::query_as(
        "SELECT memory_id, content, category, status, effective_until, scope FROM memories \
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
            |(memory_id, content, category, status, effective_until, scope)| Memory {
                memory_id,
                content,
                category,
                status,
                effective_until,
                scope: serde_json::from_str(&scope).unwrap_or_default(),
            },
        )
        .collect())
}

/// scope 列默认值（空对象 = 全局生效）。
pub const GLOBAL_SCOPE: &str = "{}";

/// 标注已审核记忆的适用范围（人工裁决动作；detailed-design §3.6 第 3 轮）。
/// scope 必须是 JSON 对象；`project` 键（如有）必须是非空字符串。
pub async fn set_scope(
    pool: &SqlitePool,
    person_id: &str,
    memory_id: &str,
    scope: serde_json::Value,
) -> Result<()> {
    if !scope.is_object() {
        return Err(AipError::Usage("scope 必须是 JSON 对象".into()));
    }
    if let Some(p) = scope.get("project") {
        let ok = p.as_str().map(|s| !s.trim().is_empty()).unwrap_or(false);
        if !ok {
            return Err(AipError::Usage("scope.project 必须是非空字符串".into()));
        }
    }
    if let Some(o) = scope.get("one_off") {
        if !o.is_boolean() {
            return Err(AipError::Usage("scope.one_off 必须是布尔值".into()));
        }
    }
    let r = sqlx::query(
        "UPDATE memories SET scope=? WHERE person_id=? AND memory_id=? AND status='active'",
    )
    .bind(scope.to_string())
    .bind(person_id)
    .bind(memory_id)
    .execute(pool)
    .await?;
    if r.rows_affected() == 0 {
        return Err(AipError::Usage(format!(
            "记忆不存在或非 active：{memory_id}"
        )));
    }
    crate::services::audit::record(
        pool,
        None,
        Some(person_id),
        "user",
        "memory.scoped",
        serde_json::json!({"memory_id": memory_id, "scope": scope}),
    )
    .await?;
    Ok(())
}

/// 字符 trigram 覆盖度：query 的 trigram 有多少出现在 content 里（0.0–1.0）。
/// query 无足够 trigram 时返回 0（不影响既有排序）。
fn trigram_coverage(query: &str, content: &str) -> f64 {
    fn trigrams(s: &str) -> std::collections::HashSet<Vec<char>> {
        let chars: Vec<char> = s
            .to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect();
        if chars.len() < 3 {
            return std::collections::HashSet::new();
        }
        (0..chars.len() - 2)
            .map(|i| chars[i..i + 3].to_vec())
            .collect()
    }
    let q = trigrams(query);
    if q.is_empty() {
        return 0.0;
    }
    let c = trigrams(content);
    let hit = q.iter().filter(|t| c.contains(*t)).count();
    hit as f64 / q.len() as f64
}

/// rule 语句形态约定 `<条件> 时，<行为>`（§9.2）的确定性解析。
fn rule_condition_action(content: &str) -> Option<(String, String)> {
    let (cond, action) = content.split_once("时，")?;
    let norm = |s: &str| s.trim().chars().filter(|c| !c.is_whitespace()).collect();
    Some((norm(cond), norm(action)))
}

/// 记忆的作用域项目键（None = 全局）。
fn scope_project(scope: &serde_json::Value) -> Option<&str> {
    scope
        .get("project")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
}

/// 成长四分类（派生，零新列；detailed-design §9.2 第 5 轮）：
/// `scope.one_off=true` → `one_off`（一次性要求，交付即消费）；
/// `scope.project` 非空 → `project_pref`（项目偏好）；`category=fact` →
/// `fact_fix`（事实纠正）；其余全局规则/偏好 → `general`（通用技能与偏好）。
pub fn classify(m: &Memory) -> &'static str {
    if m.scope.get("one_off").and_then(|v| v.as_bool()) == Some(true) {
        return "one_off";
    }
    if scope_project(&m.scope).is_some() {
        return "project_pref";
    }
    if m.category == "fact" {
        "fact_fix"
    } else {
        "general"
    }
}

/// 一次性要求消费（detailed-design §9.2 第 5 轮）：任务交付点
/// （deliver 门通过 / task accept）调用——全部 one_off 记忆置 expired + audit。
/// 对话不消费；任务未完成不消费（Paused/NeedsHuman/Failed 不经过本函数）。
pub async fn consume_one_off(pool: &SqlitePool, person_id: &str) -> Result<u64> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT memory_id, scope FROM memories WHERE person_id=? AND status='active'",
    )
    .bind(person_id)
    .fetch_all(pool)
    .await?;
    let mut n = 0u64;
    for (memory_id, scope_json) in rows {
        let scope: serde_json::Value = serde_json::from_str(&scope_json).unwrap_or_default();
        if scope.get("one_off").and_then(|v| v.as_bool()) != Some(true) {
            continue;
        }
        let r = sqlx::query(
            "UPDATE memories SET status='expired' WHERE person_id=? AND memory_id=? AND status='active'",
        )
        .bind(person_id)
        .bind(&memory_id)
        .execute(pool)
        .await?;
        if r.rows_affected() > 0 {
            n += 1;
            crate::services::audit::record(
                pool,
                None,
                Some(person_id),
                "system:task",
                "memory.one_off_consumed",
                serde_json::json!({"memory_id": memory_id}),
            )
            .await?;
        }
    }
    Ok(n)
}

/// 上下文检索（detailed-design §3.6 迭代第 3 轮已实现形态）：
/// 先过滤（Person / active / 未过期 / 适用范围）再按相关性选择；
/// 返回集合内对 rule 类做确定性冲突对检测（同范围同条件不同行为）。
///
/// `project`：Some(项目) = 项目视图（全局记忆 + 该项目记忆）；
/// None = 对话全局视图（全部可见，靠 scope 标注说明适用范围）。
pub async fn select_for_context(
    pool: &SqlitePool,
    person_id: &str,
    project: Option<&str>,
    query: &str,
    limit: i64,
) -> Result<Vec<ContextMemory>> {
    select_for_turn(pool, person_id, project, None, query, limit).await
}

pub async fn select_for_turn(
    pool: &SqlitePool,
    person_id: &str,
    project: Option<&str>,
    conversation: Option<&str>,
    query: &str,
    limit: i64,
) -> Result<Vec<ContextMemory>> {
    let rows: Vec<(String, String, String, String, Option<String>, String)> = sqlx::query_as(
        "SELECT memory_id, content, category, status, effective_until, scope FROM memories \
         WHERE person_id=? AND status='active' \
           AND (effective_until IS NULL OR effective_until > ?)",
    )
    .bind(person_id)
    .bind(ids::now_iso())
    .fetch_all(pool)
    .await?;

    // 既有排序键：rule 类优先、长期（无到期）优先、临期在前
    let legacy_key = |m: &Memory| -> (i32, i64, String) {
        let rule_rank = if m.category == "rule" { 0 } else { 1 };
        match &m.effective_until {
            None => (rule_rank, 0, String::new()),
            Some(u) => (rule_rank, 1, u.clone()),
        }
    };

    let mut items: Vec<(Memory, f64)> = rows
        .into_iter()
        .map(
            |(memory_id, content, category, status, effective_until, scope_json)| {
                let scope: serde_json::Value =
                    serde_json::from_str(&scope_json).unwrap_or_default();
                let m = Memory {
                    memory_id,
                    content,
                    category,
                    status,
                    effective_until,
                    scope,
                };
                let score = trigram_coverage(query, &m.content);
                (m, score)
            },
        )
        .filter(|(m, _)| match m.scope.get("conversation") {
            None => true,
            Some(id) => conversation.is_some() && id.as_str() == conversation,
        })
        .filter(|(m, _)| match project {
            None => true, // 全局视图不按项目过滤，靠标注说明
            Some(p) => scope_project(&m.scope).is_none_or(|sp| sp == p),
        })
        .collect();
    // 相关性命中排前（分降序）；未命中按既有序补足
    items.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| legacy_key(&a.0).cmp(&legacy_key(&b.0)))
    });
    let page: Vec<Memory> = items
        .into_iter()
        .take(limit.max(0) as usize)
        .map(|(m, _)| m)
        .collect();

    // 冲突对检测（返回集合内；动态判定不写库，裁决后随状态消失）
    let mut conflict: Vec<Option<String>> = vec![None; page.len()];
    for i in 0..page.len() {
        if page[i].category != "rule" {
            continue;
        }
        // pi 保留 Option：全局 scope（None）与具名 scope 平等参与冲突检测
        let (Some((ci, ca)), pi) = (
            rule_condition_action(&page[i].content),
            scope_project(&page[i].scope),
        ) else {
            continue;
        };
        for (j, other) in page.iter().enumerate() {
            if i == j || other.category != "rule" {
                continue;
            }
            let Some((cj, aj)) = rule_condition_action(&other.content) else {
                continue;
            };
            if scope_project(&other.scope) == pi && ci == cj && ca != aj {
                conflict[i] = Some(other.memory_id.clone());
                break;
            }
        }
    }
    Ok(page
        .into_iter()
        .zip(conflict)
        .map(|(memory, conflict_with)| ContextMemory {
            memory,
            conflict_with,
        })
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

/// Source references for the management view only. Never inject excerpts into model context.
pub async fn active_review_refs(pool: &SqlitePool, pid: &str) -> Result<serde_json::Value> {
    let rows:Vec<(String,String)>=sqlx::query_as("SELECT memory_id,source_refs FROM memories WHERE person_id=? AND status='active' AND (effective_until IS NULL OR effective_until>?) AND json_extract(source_refs,'$[0].source')='task.review'").bind(pid).bind(ids::now_iso()).fetch_all(pool).await?;
    let mut refs = serde_json::json!({});
    for (id, raw) in rows {
        refs[id] = serde_json::from_str(&raw)?;
    }
    Ok(refs)
}
