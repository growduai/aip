//! Conversation 服务（detailed-design §3.10、§4.3）：会话与消息的领域操作。
//! 状态迁移只能经本服务完成。

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::error::Result;
use crate::ids;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Conversation {
    pub conversation_id: String,
    pub person_id: String,
    pub title: String,
    pub status: String,
    pub model_profile: String,
    pub privacy_snapshot_hash: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub conversation_id: String,
    pub seq: i64,
    pub role: String,
    pub content_text: Option<String>,
    pub content_ref: Option<String>,
    pub sensitive_level: String,
    pub run_id: Option<String>,
    pub created_at: String,
}

pub async fn create(
    pool: &SqlitePool,
    person_id: &str,
    model_profile: &str,
    privacy_snapshot_hash: &str,
) -> Result<Conversation> {
    let now = ids::now_iso();
    crate::app::person::ensure_active(pool, person_id).await?;
    let conv = Conversation {
        conversation_id: ids::new_id(),
        person_id: person_id.to_string(),
        title: String::new(),
        status: "active".into(),
        model_profile: model_profile.to_string(),
        privacy_snapshot_hash: privacy_snapshot_hash.to_string(),
        created_at: now.clone(),
        updated_at: now,
    };
    sqlx::query(
        "INSERT INTO conversations (conversation_id, person_id, title, status, model_profile, \
         privacy_snapshot_hash, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&conv.conversation_id)
    .bind(&conv.person_id)
    .bind(&conv.title)
    .bind(&conv.status)
    .bind(&conv.model_profile)
    .bind(&conv.privacy_snapshot_hash)
    .bind(&conv.created_at)
    .bind(&conv.updated_at)
    .execute(pool)
    .await?;
    Ok(conv)
}

pub async fn get(pool: &SqlitePool, conversation_id: &str) -> Result<Option<Conversation>> {
    let row = sqlx::query_as(
        "SELECT conversation_id, person_id, title, status, model_profile, privacy_snapshot_hash, \
         created_at, updated_at FROM conversations WHERE conversation_id = ?",
    )
    .bind(conversation_id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(
        |(
            conversation_id,
            person_id,
            title,
            status,
            model_profile,
            privacy_snapshot_hash,
            created_at,
            updated_at,
        )| Conversation {
            conversation_id,
            person_id,
            title,
            status,
            model_profile,
            privacy_snapshot_hash,
            created_at,
            updated_at,
        },
    ))
}

pub async fn append_message(
    pool: &SqlitePool,
    conversation_id: &str,
    role: &str,
    content: Option<&str>,
    content_ref: Option<&str>,
    run_id: Option<&str>,
) -> Result<i64> {
    let seq: (i64,) =
        sqlx::query_as("SELECT COALESCE(MAX(seq), 0) + 1 FROM messages WHERE conversation_id = ?")
            .bind(conversation_id)
            .fetch_one(pool)
            .await?;
    sqlx::query(
        "INSERT INTO messages (conversation_id, seq, role, content_text, content_ref, run_id, created_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(conversation_id)
    .bind(seq.0)
    .bind(role)
    .bind(content)
    .bind(content_ref)
    .bind(run_id)
    .bind(ids::now_iso())
    .execute(pool)
    .await?;
    sqlx::query("UPDATE conversations SET updated_at = ? WHERE conversation_id = ?")
        .bind(ids::now_iso())
        .bind(conversation_id)
        .execute(pool)
        .await?;
    Ok(seq.0)
}

/// 最近 N 条对话消息（含 tool 结果行——工具循环回填内容，§6.4）。
pub async fn recent_messages(
    pool: &SqlitePool,
    conversation_id: &str,
    limit: i64,
) -> Result<Vec<Message>> {
    let rows: Vec<(i64, String, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT seq, role, content_text, content_ref FROM messages \
         WHERE conversation_id = ? AND role IN ('user','assistant','tool') \
         ORDER BY seq DESC LIMIT ?",
    )
    .bind(conversation_id)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    let now = ids::now_iso();
    Ok(rows
        .into_iter()
        .rev()
        .map(|(seq, role, content_text, content_ref)| Message {
            conversation_id: conversation_id.to_string(),
            seq,
            role,
            content_text,
            content_ref,
            sensitive_level: "private".into(),
            run_id: None,
            created_at: now.clone(),
        })
        .collect())
}
