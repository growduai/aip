//! 审核快照：能力跑完的东西要人过目才能往下走。
//!
//! 审核对象由能力清单声明（`operation_specs.<op>.review_artifact`）：
//! 宿主只负责把产物拍成快照、记录人的决定，不认「口播」这种业务形态。
//! 清单没声明审核对象，这个操作就不进审核——宿主不替能力方猜。

use crate::{
    error::{AipError, Result},
    ids,
};
use serde_json::{json, Value};
use sqlx::{SqliteConnection, SqlitePool};
use std::path::Path;

fn conflict() -> AipError {
    AipError::Conflict("审核版本、来源或状态不匹配".into())
}

/// 一条审核快照：版本、产物类型、产物摘要、正文与状态。
type Snapshot = (i64, String, String, String, String, String);

async fn latest(conn: &mut SqliteConnection, task: &str) -> Result<Snapshot> {
    sqlx::query_as("SELECT revision,artifact_kind,artifact_sha256,body,status,source_sha256 FROM reviews WHERE task_id=? ORDER BY revision DESC LIMIT 1")
        .bind(task).fetch_optional(conn).await?.ok_or_else(conflict)
}

/// 这个操作的审核对象是什么：清单说了算；没声明就没有审核。
async fn review_artifact(
    conn: &mut SqliteConnection,
    capability_id: &str,
    operation: &str,
) -> Result<Option<String>> {
    let Some(installed) = super::capability::installed_by_id(conn, capability_id).await? else {
        return Ok(None);
    };
    let Some(declaration) = installed.manifest.operation_specs.get(operation) else {
        return Ok(None);
    };
    Ok(declaration.review_artifact.clone())
}

pub(super) async fn ensure_snapshot(
    conn: &mut SqliteConnection,
    root: &Path,
    task: &str,
) -> Result<bool> {
    let present = load_snapshot(conn, root, task).await?;
    if !present
        && sqlx::query_scalar::<_, i64>("SELECT EXISTS(SELECT 1 FROM reviews WHERE task_id=?)")
            .bind(task)
            .fetch_one(&mut *conn)
            .await?
            != 0
    {
        return Err(conflict());
    }
    Ok(present)
}

async fn load_snapshot(conn: &mut SqliteConnection, root: &Path, task: &str) -> Result<bool> {
    let row:Option<(String,String,Option<String>)>=sqlx::query_as(
        "SELECT s.step_id,s.input_refs,i.response_json FROM task_steps s LEFT JOIN capability_invocations i ON s.task_id=i.task_id AND s.step_id=i.step_id AND i.state='completed' WHERE s.task_id=? AND s.ordinal=0 AND s.kind='tool'")
        .bind(task).fetch_optional(&mut *conn).await?;
    let Some((step, raw, receipt)) = row else {
        return Ok(false);
    };
    let spec: super::task::StepSpec = serde_json::from_str(&raw)?;
    let req: Value =
        serde_json::from_str(spec.content.as_deref().unwrap_or("")).unwrap_or_default();
    // 审核对象由能力清单声明：只有声明了审核产物的操作才进入审核快照。
    let capability_id = spec.name.clone().unwrap_or_default();
    let operation = req["operation"].as_str().unwrap_or_default().to_string();
    let Some(kind) = review_artifact(conn, &capability_id, &operation).await? else {
        return Ok(false);
    };
    let dir = super::task::step_dir(root, task, &step)?;
    super::capability::validate_inputs(&dir, req.get("inputs"))?;
    let source = req["inputs"][0]["sha256"].as_str().ok_or_else(conflict)?;
    let response: super::capability::CapabilityResponse =
        serde_json::from_str(&receipt.ok_or_else(conflict)?)?;
    let matched: Vec<&super::capability::Artifact> = response
        .artifacts
        .iter()
        .filter(|a| a.kind == kind)
        .collect();
    let [artifact] = matched.as_slice() else {
        return Err(conflict());
    };
    super::capability::validate_artifact(&dir, &dir, artifact)?;
    let body = std::fs::read_to_string(dir.join(&artifact.path))?;
    if body.trim().is_empty() || ids::sha256_hex(body.as_bytes()) != artifact.sha256 {
        return Err(conflict());
    }
    sqlx::query("INSERT INTO reviews(task_id,revision,artifact_kind,source_sha256,artifact_sha256,body,status) VALUES(?,1,?,?,?,?,'pending') ON CONFLICT(task_id,revision) DO NOTHING")
        .bind(task).bind(&kind).bind(source).bind(&artifact.sha256).bind(body).execute(&mut *conn).await?;
    let original:(String,String,String)=sqlx::query_as("SELECT artifact_kind,source_sha256,artifact_sha256 FROM reviews WHERE task_id=? AND revision=1").bind(task).fetch_one(&mut *conn).await?;
    if original.0 != kind || original.1 != source || original.2 != artifact.sha256 {
        return Err(conflict());
    }
    Ok(true)
}

/// 审核快照的对外样子：版本、产物类型、摘要、正文与状态。
fn snapshot_value(
    rev: i64,
    kind: &str,
    source: &str,
    hash: &str,
    body: &str,
    status: &str,
) -> Value {
    json!({
        "revision": rev,
        "artifact_kind": kind,
        "source_sha256": source,
        "sha256": hash,
        "body": body,
        "status": status,
    })
}

/// Only an explicitly absent review may use the plain acceptance path.
pub async fn for_display(pool: &SqlitePool, root: &Path, task: &str) -> Result<Option<Value>> {
    let mut tx = pool.begin().await?;
    let state: String = sqlx::query_scalar("SELECT state FROM tasks WHERE task_id=?")
        .bind(task)
        .fetch_one(&mut *tx)
        .await?;
    if state == "ReviewRequired" {
        if !ensure_snapshot(&mut tx, root, task).await? {
            return Ok(None);
        }
    } else if state == "Completed" {
        if sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM reviews WHERE task_id=?")
            .bind(task)
            .fetch_one(&mut *tx)
            .await?
            == 0
        {
            return Ok(None);
        }
    } else {
        return Err(conflict());
    }
    let (rev, kind, hash, body, status, source) = latest(&mut tx, task).await?;
    if ids::sha256_hex(body.as_bytes()) != hash || (state == "Completed" && status != "accepted") {
        return Err(conflict());
    }
    let mut result = snapshot_value(rev, &kind, &source, &hash, &body, &status);
    let note: Option<String> =
        sqlx::query_scalar("SELECT note FROM reviews WHERE task_id=? AND revision=?")
            .bind(task)
            .bind(rev)
            .fetch_one(&mut *tx)
            .await?;
    result["note"] = json!(note);
    tx.commit().await?;
    Ok(Some(result))
}

pub async fn review(
    pool: &SqlitePool,
    root: &Path,
    task: &str,
    note: Option<&str>,
    revision: Option<&Path>,
) -> Result<Value> {
    review_checked(pool, root, task, note, revision, None).await
}

/// Bind a decision from a long-lived client to the revision it displayed.
pub async fn review_checked(
    pool: &SqlitePool,
    root: &Path,
    task: &str,
    note: Option<&str>,
    revision: Option<&Path>,
    expected: Option<(i64, &str)>,
) -> Result<Value> {
    let mut tx = pool.begin().await?;
    let state: String = sqlx::query_scalar("SELECT state FROM tasks WHERE task_id=?")
        .bind(task)
        .fetch_one(&mut *tx)
        .await?;
    if state == "Completed" && note.is_none() && revision.is_none() {
        let (rev, kind, hash, body, status, source) = latest(&mut tx, task).await?;
        if status != "accepted" || ids::sha256_hex(body.as_bytes()) != hash {
            return Err(conflict());
        }
        tx.commit().await?;
        return Ok(snapshot_value(rev, &kind, &source, &hash, &body, &status));
    }
    if state != "ReviewRequired" || !ensure_snapshot(&mut tx, root, task).await? {
        return Err(conflict());
    }
    let (rev, kind, hash, _, status, source) = latest(&mut tx, task).await?;
    if expected.is_some_and(|(v, h)| v != rev || h != hash) {
        return Err(AipError::Conflict(
            "审核内容已更新，请重新加载任务并核对新版。".into(),
        ));
    }
    if let Some(reason) = note {
        if status != "pending" || reason.trim().is_empty() {
            return Err(conflict());
        }
        sqlx::query("UPDATE reviews SET status='returned',note=?,decided_at=? WHERE task_id=? AND revision=?")
            .bind(reason).bind(ids::now_iso()).bind(task).bind(rev).execute(&mut *tx).await?;
    } else if let Some(path) = revision {
        let body = std::fs::read_to_string(path)?;
        let digest = ids::sha256_hex(body.as_bytes());
        if status != "returned" || body.trim().is_empty() || body.contains('\0') || digest == hash {
            return Err(conflict());
        }
        sqlx::query("INSERT INTO reviews(task_id,revision,artifact_kind,source_sha256,artifact_sha256,body,status) VALUES(?,?,?,?,?,?,'pending')")
            .bind(task).bind(rev+1).bind(&kind).bind(&source).bind(&digest).bind(body).execute(&mut *tx).await?;
    }
    let (rev, kind, hash, body, status, source) = latest(&mut tx, task).await?;
    let note: Option<String> =
        sqlx::query_scalar("SELECT note FROM reviews WHERE task_id=? AND revision=?")
            .bind(task)
            .bind(rev)
            .fetch_one(&mut *tx)
            .await?;
    tx.commit().await?;
    let mut value = snapshot_value(rev, &kind, &source, &hash, &body, &status);
    value["note"] = match note {
        Some(note) => json!(note),
        None => Value::Null,
    };
    Ok(value)
}

pub(super) async fn accept(
    conn: &mut SqliteConnection,
    task: &str,
    expected: Option<&str>,
) -> Result<()> {
    let (rev, _, hash, body, status, _) = latest(conn, task).await?;
    if status != "pending"
        || expected != Some(hash.as_str())
        || ids::sha256_hex(body.as_bytes()) != hash
    {
        return Err(conflict());
    }
    sqlx::query("UPDATE reviews SET status='accepted',decided_at=? WHERE task_id=? AND revision=?")
        .bind(ids::now_iso())
        .bind(task)
        .bind(rev)
        .execute(&mut *conn)
        .await?;
    sqlx::query("UPDATE task_steps SET status='done' WHERE task_id=? AND kind='deliver'")
        .bind(task)
        .execute(conn)
        .await?;
    Ok(())
}
