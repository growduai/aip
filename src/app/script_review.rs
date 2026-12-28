use crate::{
    error::{AipError, Result},
    ids,
};
use serde_json::{json, Value};
use sqlx::{SqliteConnection, SqlitePool};
use std::path::Path;

fn conflict() -> AipError {
    AipError::Conflict("口播版本、来源或审核状态不匹配".into())
}

async fn latest(
    conn: &mut SqliteConnection,
    task: &str,
) -> Result<(i64, String, String, String, String)> {
    sqlx::query_as("SELECT revision,source_sha256,script_sha256,body,status FROM script_reviews WHERE task_id=? ORDER BY revision DESC LIMIT 1")
        .bind(task).fetch_optional(conn).await?.ok_or_else(conflict)
}

pub(super) async fn ensure_snapshot(
    conn: &mut SqliteConnection,
    root: &Path,
    task: &str,
) -> Result<bool> {
    let row:Option<(String,String,Option<String>)>=sqlx::query_as(
        "SELECT s.step_id,s.input_refs,i.response_json FROM task_steps s LEFT JOIN capability_invocations i ON s.task_id=i.task_id AND s.step_id=i.step_id AND i.state='completed' WHERE s.task_id=? AND s.ordinal=0 AND s.kind='tool'")
        .bind(task).fetch_optional(&mut *conn).await?;
    let Some((step, raw, receipt)) = row else {
        return Ok(false);
    };
    let spec: super::task::StepSpec = serde_json::from_str(&raw)?;
    let req: Value =
        serde_json::from_str(spec.content.as_deref().unwrap_or("")).unwrap_or_default();
    // 审核对象由能力清单声明：只有声明了人工审核的操作才进入审核快照。
    let capability_id = spec.name.clone().unwrap_or_default();
    let operation = req["operation"].as_str().unwrap_or_default().to_string();
    let declaration = match super::capability::installed_by_id(conn, &capability_id).await? {
        Some(installed) => installed.manifest.operation_specs.get(&operation).cloned(),
        None => None,
    };
    // 审核快照的产物类型由能力清单声明；未声明的历史清单按旧规则只认 script 产物。
    let review_artifact = match &declaration {
        Some(declaration) => match declaration.review_artifact.clone() {
            Some(kind) => Some(kind),
            None => return Ok(false),
        },
        None => {
            // 未声明 operation_specs 的历史清单：只有口播提案进入审核快照。
            if operation != "script.propose" {
                return Ok(false);
            }
            Some("script".to_string())
        }
    };
    let dir = super::task::step_dir(root, task, &step)?;
    super::capability::validate_inputs(&dir, req.get("inputs"))?;
    let source = req["inputs"][0]["sha256"].as_str().ok_or_else(conflict)?;
    let response: super::capability::CapabilityResponse =
        serde_json::from_str(&receipt.ok_or_else(conflict)?)?;
    let matched: Vec<&super::capability::Artifact> = response
        .artifacts
        .iter()
        .filter(|a| match &review_artifact {
            Some(kind) => &a.kind == kind,
            None => true,
        })
        .collect();
    let [script] = matched.as_slice() else {
        return Err(conflict());
    };
    super::capability::validate_artifact(&dir, &dir, script)?;
    let body = std::fs::read_to_string(dir.join(&script.path))?;
    if body.trim().is_empty() || ids::sha256_hex(body.as_bytes()) != script.sha256 {
        return Err(conflict());
    }
    sqlx::query("INSERT INTO script_reviews(task_id,revision,source_sha256,script_sha256,body,status) VALUES(?,1,?,?,?,'pending') ON CONFLICT(task_id,revision) DO NOTHING")
        .bind(task).bind(source).bind(&script.sha256).bind(body).execute(&mut *conn).await?;
    Ok(true)
}

pub async fn review(
    pool: &SqlitePool,
    root: &Path,
    task: &str,
    note: Option<&str>,
    revision: Option<&Path>,
) -> Result<Value> {
    let mut tx = pool.begin().await?;
    let state: String = sqlx::query_scalar("SELECT state FROM tasks WHERE task_id=?")
        .bind(task)
        .fetch_one(&mut *tx)
        .await?;
    if state == "Completed" && note.is_none() && revision.is_none() {
        let (rev, source, hash, body, status) = latest(&mut tx, task).await?;
        if status != "accepted" || ids::sha256_hex(body.as_bytes()) != hash {
            return Err(conflict());
        }
        tx.commit().await?;
        return Ok(
            json!({"revision":rev,"source_sha256":source,"sha256":hash,"body":body,"status":status}),
        );
    }
    if state != "ReviewRequired" || !ensure_snapshot(&mut tx, root, task).await? {
        return Err(conflict());
    }
    let (rev, source, hash, _, status) = latest(&mut tx, task).await?;
    if let Some(reason) = note {
        if status != "pending" || reason.trim().is_empty() {
            return Err(conflict());
        }
        sqlx::query("UPDATE script_reviews SET status='returned',note=?,decided_at=? WHERE task_id=? AND revision=?")
            .bind(reason).bind(ids::now_iso()).bind(task).bind(rev).execute(&mut *tx).await?;
    } else if let Some(path) = revision {
        let body = std::fs::read_to_string(path)?;
        let digest = ids::sha256_hex(body.as_bytes());
        if status != "returned" || body.trim().is_empty() || body.contains('\0') || digest == hash {
            return Err(conflict());
        }
        sqlx::query("INSERT INTO script_reviews(task_id,revision,source_sha256,script_sha256,body,status) VALUES(?,?,?,?,?,'pending')")
            .bind(task).bind(rev+1).bind(source).bind(digest).bind(body).execute(&mut *tx).await?;
    }
    let (rev, source, hash, body, status) = latest(&mut tx, task).await?;
    let note: Option<String> =
        sqlx::query_scalar("SELECT note FROM script_reviews WHERE task_id=? AND revision=?")
            .bind(task)
            .bind(rev)
            .fetch_one(&mut *tx)
            .await?;
    tx.commit().await?;
    Ok(
        json!({"revision":rev,"source_sha256":source,"sha256":hash,"body":body,"status":status,"note":note}),
    )
}

pub(super) async fn accept(
    conn: &mut SqliteConnection,
    task: &str,
    expected: Option<&str>,
) -> Result<()> {
    let (rev, _, hash, body, status) = latest(conn, task).await?;
    if status != "pending"
        || expected != Some(hash.as_str())
        || ids::sha256_hex(body.as_bytes()) != hash
    {
        return Err(conflict());
    }
    sqlx::query(
        "UPDATE script_reviews SET status='accepted',decided_at=? WHERE task_id=? AND revision=?",
    )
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
