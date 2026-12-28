//! Compatibility hooks for existing production and course workflows.
//! New capability packages use the generic protocol without adding hooks.
use super::task::{step_dir, StepSpec};
use crate::{
    error::{AipError, Result},
    ids,
};
use sqlx::SqlitePool;
use std::path::Path;
pub(super) fn validate(steps: &[StepSpec]) -> Result<()> {
    for (index, step) in steps.iter().enumerate() {
        if step.kind != "tool" {
            continue;
        }
        let Some(req) = step
            .content
            .as_deref()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok())
        else {
            continue;
        };
        if req["operation"] == "script.propose"
            && (index != 0
                || steps.len() != 3
                || steps[1].kind != "review"
                || steps[2].kind != "deliver")
        {
            return Err(AipError::Usage(
                "口播草稿必须单独执行，步骤为 script.propose、review、deliver".into(),
            ));
        }
        if let Some(queue) = req.get("document_queue") {
            super::sequence::Queue::parse(queue)?;
            if index != 0
                || req["operation"] != "document.propose"
                || steps.len() != 3
                || steps[1].kind != "review"
                || steps[2].kind != "deliver"
                || !queue
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|row| row["id"] == req["item_id"])
            {
                return Err(AipError::Usage(
                    "顺序任务需要有效 item_id 和 aik document.propose、review、deliver 三步".into(),
                ));
            }
        }
    }
    Ok(())
}
#[allow(clippy::too_many_arguments)]
pub(super) async fn prepare(
    pool: &SqlitePool,
    ws_root: &Path,
    operation: &str,
    person_id: &str,
    person_revision: Option<&str>,
    task_dir: &Path,
    object: &mut serde_json::Map<String, serde_json::Value>,
) -> Result<()> {
    if matches!(operation, "storyboard.plan" | "video.render") {
        let parent = object
            .get("script_task_id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| AipError::Usage("缺少 script_task_id".into()))?;
        let parent_revision: Option<String> =
            sqlx::query_scalar("SELECT person_revision FROM tasks WHERE task_id=? AND person_id=?")
                .bind(parent)
                .bind(person_id)
                .fetch_optional(pool)
                .await?
                .ok_or_else(|| AipError::PolicyDenied("找不到当前人物的口播任务".into()))?;
        if parent_revision.as_deref() != person_revision {
            return Err(AipError::Conflict("口播和视频任务的人物版本不一致".into()));
        }
        let recording =
            super::recording::recording(pool, ws_root, person_id, parent, None, None).await?;
        let script = super::script_review::review(pool, ws_root, parent, None, None).await?;
        if script["status"] != "accepted" || script["sha256"] != recording["script_sha256"] {
            return Err(AipError::Conflict("口播与录音版本不匹配".into()));
        }
        object.remove("identity");
        if let Some(profile) = super::identity::stage(
            pool,
            ws_root,
            person_id,
            person_revision,
            task_dir,
            operation == "video.render",
        )
        .await?
        {
            let mut profile = profile;
            if let Some(map) = profile.as_object_mut() {
                map.remove("candidates");
            }
            object.insert("identity".into(), profile);
        }
        if operation == "video.render" {
            use std::io::Write;
            let hash = recording["recording_sha256"]
                .as_str()
                .ok_or_else(|| AipError::Conflict("缺少录音摘要".into()))?;
            let bytes = crate::adapters::objects::read_object(ws_root, hash).await?;
            let path = task_dir.join("recording.wav");
            if path.is_symlink() {
                return Err(AipError::PolicyDenied("录音路径不能为符号链接".into()));
            }
            if !path.exists() {
                let mut tmp = tempfile::NamedTempFile::new_in(task_dir)?;
                tmp.write_all(&bytes)?;
                tmp.persist_noclobber(path).map_err(|e| e.error)?;
            }
            object.insert(
                "inputs".into(),
                serde_json::json!([{"kind":"recording","path":"recording.wav","sha256":hash}]),
            );
        }
        object.insert("script".into(), script);
        object.insert("recording".into(), recording);
    }
    Ok(())
}
pub(super) async fn accept(
    pool: &SqlitePool,
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    person_id: &str,
    task_id: &str,
    script_hash: Option<&str>,
) -> Result<()> {
    let options = pool.connect_options();
    let root = options
        .get_filename()
        .parent()
        .ok_or_else(|| AipError::Usage("无法定位工作区".into()))?;
    if super::script_review::ensure_snapshot(tx, root, task_id).await? {
        super::script_review::accept(tx, task_id, script_hash).await?;
    } else if script_hash.is_some() {
        return Err(AipError::Usage("非口播任务".into()));
    }
    let first: Option<(String, String)> = sqlx::query_as(
        "SELECT step_id,input_refs FROM task_steps WHERE task_id=? AND ordinal=0 AND kind='tool'",
    )
    .bind(task_id)
    .fetch_optional(&mut **tx)
    .await?;
    if let Some((step, raw)) = first {
        let spec: StepSpec = serde_json::from_str(&raw)?;
        let req: serde_json::Value =
            serde_json::from_str(spec.content.as_deref().unwrap_or("")).unwrap_or_default();
        if let Some(rows) = req.get("document_queue") {
            let receipt:String=sqlx::query_scalar("SELECT response_json FROM capability_invocations WHERE task_id=? AND step_id=? AND state='completed' AND operation='document.propose'")
                .bind(task_id).bind(&step).fetch_optional(&mut **tx).await?.ok_or_else(||AipError::Conflict("缺少草稿完成回执".into()))?;
            let response: super::capability::CapabilityResponse = serde_json::from_str(&receipt)?;
            let [artifact] = response.artifacts.as_slice() else {
                return Err(AipError::Conflict("需要唯一草稿".into()));
            };
            if artifact.kind != "draft" {
                return Err(AipError::Conflict("需要草稿产物".into()));
            }
            let options = pool.connect_options();
            let root = options
                .get_filename()
                .parent()
                .ok_or_else(|| AipError::Usage("无法定位工作区".into()))?;
            let bytes = std::fs::read(step_dir(root, task_id, &step)?.join(&artifact.path))?;
            if ids::sha256_hex(&bytes) != artifact.sha256 {
                return Err(AipError::Conflict("草稿已变化".into()));
            }
            super::sequence::Queue::parse(rows)?
                .record(
                    tx,
                    person_id,
                    task_id,
                    req["item_id"].as_str().unwrap_or_default(),
                    &bytes,
                )
                .await?;
            sqlx::query("UPDATE task_steps SET status='done' WHERE task_id=? AND kind='deliver'")
                .bind(task_id)
                .execute(&mut **tx)
                .await?;
        }
    }
    Ok(())
}
