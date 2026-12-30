use super::goal;
use crate::error::{AipError, Result};
use serde_json::{json, Value};
use sqlx::SqlitePool;
use std::path::Path;

pub async fn command(pool: &SqlitePool, root: &Path, pid: &str, line: &str) -> Result<Value> {
    let (verb, id) = line
        .trim()
        .split_once(' ')
        .ok_or_else(|| AipError::Usage("/work status|run|pause|resume|cancel 目标编号".into()))?;
    let mut g = goal::load(pool, pid, id.trim()).await?;
    let _lease = super::runtime_lock::reserve(root, &g.person_id)?;
    match verb {
        "status" => {}
        "run" => g.run(pool, root).await?,
        "pause" | "resume" | "cancel" => g.control(pool, verb).await?,
        _ => return Err(AipError::Usage("未知工作指令".into())),
    }
    Ok(
        json!({"goal":g.id,"status":g.status,"reason":g.reason,"actions":g.actions,"evidence":g.evidence,"candidates":g.candidates}),
    )
}
