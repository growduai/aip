//! 审计服务（detailed-design §3.12/§12.3）：append-only，一切副作用的统一记录面。

use serde_json::Value;
use sqlx::SqlitePool;

use crate::error::Result;
use crate::ids;

pub async fn record<'e>(
    pool: impl sqlx::Executor<'e, Database = sqlx::Sqlite>,
    trace_id: Option<&str>,
    person_id: Option<&str>,
    actor: &str,
    event_type: &str,
    subject_refs: Value,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO audit_events (trace_id, person_id, actor, event_type, subject_refs, created_at) \
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(trace_id.unwrap_or("-"))
    .bind(person_id)
    .bind(actor)
    .bind(event_type)
    .bind(subject_refs.to_string())
    .bind(ids::now_iso())
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn count(pool: &SqlitePool) -> Result<u64> {
    let row: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM audit_events")
        .fetch_one(pool)
        .await?;
    Ok(row.0 as u64)
}
