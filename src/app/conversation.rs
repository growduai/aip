//! conversation 管理用例（runtime.md §7）：list/show/delete。
//! 删除为软删（status='deleted'），不级联删除衍生的记忆/知识（testing.md 不变量）。

use sqlx::SqlitePool;

use crate::error::{Result, VpeopleError};
use crate::services::conversation::{self, Conversation, Message};

pub async fn list(pool: &SqlitePool, person_id: Option<&str>) -> Result<Vec<Conversation>> {
    let rows = if let Some(pid) = person_id {
        sqlx::query_as(
            "SELECT conversation_id, person_id, title, status, model_profile, privacy_snapshot_hash, \
             created_at, updated_at FROM conversations WHERE status='active' AND person_id=? \
             ORDER BY updated_at DESC",
        )
        .bind(pid)
        .fetch_all(pool)
        .await?
    } else {
        sqlx::query_as(
            "SELECT conversation_id, person_id, title, status, model_profile, privacy_snapshot_hash, \
             created_at, updated_at FROM conversations WHERE status='active' ORDER BY updated_at DESC",
        )
        .fetch_all(pool)
        .await?
    };
    Ok(rows
        .into_iter()
        .map(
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
        )
        .collect())
}

pub async fn messages(pool: &SqlitePool, conversation_id: &str) -> Result<Vec<Message>> {
    let rows: Vec<(i64, String, Option<String>, Option<String>, String)> = sqlx::query_as(
        "SELECT seq, role, content_text, content_ref, created_at FROM messages \
         WHERE conversation_id = ? ORDER BY seq",
    )
    .bind(conversation_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(seq, role, content_text, content_ref, created_at)| Message {
                conversation_id: conversation_id.to_string(),
                seq,
                role,
                content_text,
                content_ref,
                sensitive_level: "private".into(),
                run_id: None,
                created_at,
            },
        )
        .collect())
}

pub async fn soft_delete(pool: &SqlitePool, conversation_id: &str) -> Result<()> {
    let exists = conversation::get(pool, conversation_id).await?;
    if exists.is_none() {
        return Err(VpeopleError::ConversationMissing(
            conversation_id.to_string(),
        ));
    }
    sqlx::query(
        "UPDATE conversations SET status='deleted', updated_at=? WHERE conversation_id = ?",
    )
    .bind(crate::ids::now_iso())
    .bind(conversation_id)
    .execute(pool)
    .await?;
    crate::services::audit::record(
        pool,
        None,
        exists.as_ref().map(|c| c.person_id.as_str()),
        "user",
        "conversation.deleted",
        serde_json::json!({"conversation_id": conversation_id}),
    )
    .await?;
    Ok(())
}
