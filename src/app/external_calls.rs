//! Persist intent before sending. Never hold a database transaction across network I/O.
use crate::{
    error::{AipError, Result},
    ids,
};
use serde_json::{json, Value};
use sqlx::SqlitePool;

pub(crate) async fn begin(
    pool: &SqlitePool,
    pid: &str,
    kind: &str,
    provider: &str,
    key: &str,
) -> Result<String> {
    let id = ids::new_id();
    let now = ids::now_iso();
    let row=sqlx::query("INSERT INTO external_calls(id,person_id,kind,provider,fingerprint,state,created_at,updated_at) VALUES(?,?,?,?,?,'pending',?,?) ON CONFLICT DO NOTHING")
 .bind(&id).bind(pid).bind(kind).bind(provider).bind(key).bind(&now).bind(&now).execute(pool).await?;
    if row.rows_affected() != 1 {
        return Err(AipError::Conflict(
            "相同请求正在执行或结果未知。请先在人物素材中核实外部调用，避免重复计费。".into(),
        ));
    }
    Ok(id)
}
pub(crate) async fn finish(pool: &SqlitePool, id: &str) -> Result<()> {
    let row = sqlx::query(
        "UPDATE external_calls SET state='completed',updated_at=? WHERE id=? AND state='pending'",
    )
    .bind(ids::now_iso())
    .bind(id)
    .execute(pool)
    .await?;
    if row.rows_affected() != 1 {
        return Err(AipError::Conflict("请求状态已变化".into()));
    }
    Ok(())
}
pub(crate) async fn resume_video(
    pool: &SqlitePool,
    pid: &str,
    key: &str,
) -> Result<Option<String>> {
    Ok(sqlx::query_scalar("SELECT remote_ref FROM external_calls WHERE person_id=? AND kind='video' AND fingerprint=? AND state='submitted'").bind(pid).bind(key).fetch_optional(pool).await?)
}
pub(crate) async fn submitted(pool: &SqlitePool, id: &str, reference: &str) -> Result<()> {
    if reference.trim().is_empty() {
        return Err(AipError::Conflict(
            "未收到视频任务编号，请核实服务商记录".into(),
        ));
    }
    let row=sqlx::query("UPDATE external_calls SET state='submitted',remote_ref=?,updated_at=? WHERE id=? AND state='pending'").bind(reference).bind(ids::now_iso()).bind(id).execute(pool).await?;
    if row.rows_affected() != 1 {
        return Err(AipError::Conflict("请求状态已变化".into()));
    }
    Ok(())
}
pub(crate) async fn delivered(
    pool: &SqlitePool,
    pid: &str,
    provider: &str,
    reference: &str,
) -> Result<()> {
    sqlx::query("UPDATE external_calls SET state='completed',updated_at=? WHERE person_id=? AND provider=? AND kind='video' AND state='submitted' AND remote_ref=?")
 .bind(ids::now_iso()).bind(pid).bind(provider).bind(reference).execute(pool).await?;
    Ok(())
}
pub async fn outstanding(pool: &SqlitePool, pid: &str) -> Result<Vec<Value>> {
    let rows:Vec<(String,String,String,String,String)>=sqlx::query_as("SELECT id,kind,provider,state,created_at FROM external_calls WHERE person_id=? AND state IN ('pending','submitted') ORDER BY created_at DESC").bind(pid).fetch_all(pool).await?;
    Ok(rows.into_iter().map(|(id,kind,provider,state,at)|json!({"id":id,"kind":kind,"provider":provider,"state":state,"at":at})).collect())
}
pub async fn clear_unfulfilled(pool: &SqlitePool, pid: &str, id: &str) -> Result<()> {
    let row=sqlx::query("UPDATE external_calls SET state='cleared',updated_at=? WHERE person_id=? AND id=? AND state='pending'").bind(ids::now_iso()).bind(pid).bind(id).execute(pool).await?;
    if row.rows_affected() != 1 {
        return Err(AipError::Conflict("该请求无法解除，刷新后再核实。".into()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn restart_and_parallel_submission() {
        let root = tempfile::tempdir().unwrap();
        crate::app::workspace::init(root.path(), false)
            .await
            .unwrap();
        let pool = crate::app::open_workspace(root.path()).await.unwrap();
        crate::app::person::create(&pool, &root.path().join("people"), "测试", "")
            .await
            .unwrap();
        let pid = crate::app::person::list(&pool)
            .await
            .unwrap()
            .remove(0)
            .person_id;
        let (a, b) = tokio::join!(
            begin(&pool, &pid, "video", "fake", "key"),
            begin(&pool, &pid, "video", "fake", "key")
        );
        assert_ne!(a.is_ok(), b.is_ok());
        let id = a.or(b).unwrap();
        pool.close().await;
        let pool = crate::app::open_workspace(root.path()).await.unwrap();
        assert!(begin(&pool, &pid, "video", "fake", "key").await.is_err());
        assert!(clear_unfulfilled(&pool, "other", &id).await.is_err());
        submitted(&pool, &id, "provider-task").await.unwrap();
        assert!(clear_unfulfilled(&pool, &pid, &id).await.is_err());
        assert_eq!(
            resume_video(&pool, &pid, "key").await.unwrap().as_deref(),
            Some("provider-task")
        );
        delivered(&pool, &pid, "fake", "provider-task")
            .await
            .unwrap();
        assert!(outstanding(&pool, &pid).await.unwrap().is_empty());
    }
}
