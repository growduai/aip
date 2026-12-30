//! Compatibility hooks for existing production and course workflows.
//! New capability packages use the generic protocol without adding hooks.
use crate::app::workflow::{step_dir, StepSpec};
use crate::{
    error::{AipError, Result},
    ids,
};
use serde_json::Value;
use sqlx::SqlitePool;
use std::path::Path;

pub(in crate::app) struct ManifestHooks;
#[async_trait::async_trait]
impl crate::app::workflow::WorkflowHook for ManifestHooks {
    /// 步骤形状校验。
    ///
    /// 人工门由能力清单声明：声明了人工审核的操作必须单独执行，
    /// 步骤是「工具 → 审核 → 交付」三步。宿主不写死哪个操作要人工门。
    async fn validate(&self, pool: &SqlitePool, steps: &[StepSpec]) -> Result<()> {
        for (index, step) in steps.iter().enumerate() {
            if step.kind != "tool" {
                continue;
            }
            let Some(req) = step
                .content
                .as_deref()
                .and_then(|s| serde_json::from_str::<Value>(s).ok())
            else {
                continue;
            };
            let operation = req["operation"].as_str().unwrap_or_default().to_string();
            let review = match step.name.as_deref() {
                Some(capability) => {
                    let mut conn = pool.acquire().await?;
                    match crate::app::capability::installed_by_id(&mut conn, capability).await? {
                        Some(installed) => installed
                            .manifest
                            .operation_specs
                            .get(&operation)
                            .map(|d| d.review)
                            .unwrap_or(false),
                        None => false,
                    }
                }
                None => false,
            };
            if review
                && (index != 0
                    || steps.len() != 3
                    || steps[1].kind != "review"
                    || steps[2].kind != "deliver")
            {
                return Err(AipError::Usage(format!(
                    "{operation} 要人工审核，步骤必须是工具、审核、交付三步"
                )));
            }
            if let Some(queue) = req.get("document_queue") {
                crate::app::sequence::Queue::parse(queue)?;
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
                        "顺序任务需要有效 item_id 和 aik document.propose、review、deliver 三步"
                            .into(),
                    ));
                }
            }
        }
        Ok(())
    }

    /// 按能力清单的阶段声明准备上游材料。
    ///
    /// 阶段要什么由清单说（`context`）：上游已接受的产物、同稿录音、人物素材。
    /// 取不到就报错——不替能力方编造材料。
    #[allow(clippy::too_many_arguments)]
    async fn prepare(
        &self,
        pool: &SqlitePool,
        ws_root: &Path,
        manifest: &crate::app::capability::CapabilityManifest,
        operation: &str,
        stage_id: Option<&str>,
        person_id: &str,
        person_revision: Option<&str>,
        task_dir: &Path,
        object: &mut serde_json::Map<String, serde_json::Value>,
    ) -> Result<()> {
        let Some(stage) = stage_declaration(manifest, operation, stage_id) else {
            return Ok(());
        };
        if stage.context.is_empty() {
            return Ok(());
        }
        let parent = object
            .get("from_task_id")
            .and_then(|v| v.as_str())
            .map(|v| v.to_string());
        if let Some(parent) = &parent {
            // 上游必须属于同一个人、同一版本。
            let parent_revision: Option<String> = sqlx::query_scalar(
                "SELECT person_revision FROM tasks WHERE task_id=? AND person_id=?",
            )
            .bind(parent)
            .bind(person_id)
            .fetch_optional(pool)
            .await?
            .ok_or_else(|| AipError::PolicyDenied("找不到上游阶段的任务".into()))?;
            if parent_revision.as_deref() != person_revision {
                return Err(AipError::Conflict(
                    "上游阶段与当前阶段的人物版本不一致".into(),
                ));
            }
        }
        let mut context = serde_json::Map::new();
        for item in &stage.context {
            match item.as_str() {
                crate::app::pipeline::CONTEXT_ARTIFACT => {
                    let Some(parent) = parent.as_deref() else {
                        return Err(AipError::Usage(format!(
                            "阶段 {} 需要上游产物，但请求里没有上游任务",
                            stage.id
                        )));
                    };
                    let artifact =
                        crate::app::stage_context::artifact(pool, ws_root, parent).await?;
                    let mut artifact = artifact;
                    artifact["task_id"] = serde_json::json!(parent);
                    context.insert("artifact".into(), artifact);
                }
                crate::app::pipeline::CONTEXT_RECORDING => {
                    let Some(parent) = parent.as_deref() else {
                        return Err(AipError::Usage(format!(
                            "阶段 {} 需要录音，但请求里没有上游任务",
                            stage.id
                        )));
                    };
                    let recording =
                        crate::app::stage_context::recording(pool, ws_root, person_id, parent)
                            .await?;
                    let hash = recording["recording_sha256"]
                        .as_str()
                        .ok_or_else(|| AipError::Conflict("缺少录音摘要".into()))?;
                    let bytes = crate::adapters::objects::read_object(ws_root, hash).await?;
                    use std::io::Write;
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
                    context.insert("recording".into(), recording);
                }
                crate::app::pipeline::CONTEXT_IDENTITY => {
                    if let Some(profile) = crate::app::identity::stage(
                        pool,
                        ws_root,
                        person_id,
                        person_revision,
                        task_dir,
                        stage.assets,
                    )
                    .await?
                    {
                        let mut profile = profile;
                        if let Some(map) = profile.as_object_mut() {
                            map.remove("candidates");
                        }
                        context.insert("identity".into(), profile);
                    }
                }
                _ => {}
            }
        }
        object.insert("context".into(), Value::Object(context));
        Ok(())
    }

    /// 找到这个操作对应的阶段声明：请求里带了阶段 id 就按它找，否则按操作找。
    async fn accept(
        &self,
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
        if crate::app::script_review::ensure_snapshot(tx, root, task_id).await? {
            crate::app::script_review::accept(tx, task_id, script_hash).await?;
        } else if script_hash.is_some() {
            return Err(AipError::Usage("任务缺少对应的审核快照".into()));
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
                let response: crate::app::capability::CapabilityResponse =
                    serde_json::from_str(&receipt)?;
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
                crate::app::sequence::Queue::parse(rows)?
                    .record(
                        tx,
                        person_id,
                        task_id,
                        req["item_id"].as_str().unwrap_or_default(),
                        &bytes,
                    )
                    .await?;
                sqlx::query(
                    "UPDATE task_steps SET status='done' WHERE task_id=? AND kind='deliver'",
                )
                .bind(task_id)
                .execute(&mut **tx)
                .await?;
            }
        }
        Ok(())
    }
}
fn stage_declaration(
    manifest: &crate::app::capability::CapabilityManifest,
    operation: &str,
    stage_id: Option<&str>,
) -> Option<crate::app::pipeline::Stage> {
    let pipelines = crate::app::pipeline::from_manifest(&manifest.id, manifest);
    if let Some(id) = stage_id {
        for pipeline in &pipelines {
            if let Some(stage) = pipeline.stage(id) {
                if stage.operation == operation {
                    return Some(stage.clone());
                }
            }
        }
    }
    for pipeline in &pipelines {
        if let Some(stage) = pipeline.stages.iter().find(|s| s.operation == operation) {
            return Some(stage.clone());
        }
    }
    None
}
