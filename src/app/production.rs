//! Unified production records orchestrate existing task, narration, storyboard,
//! render and export capabilities. Human gates stay in the underlying workflows.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{FromRow, SqlitePool};
use std::path::Path;

use crate::{
    error::{AipError, Result},
    ids,
};

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Production {
    pub production_id: String,
    pub person_id: String,
    pub title: String,
    pub source_name: String,
    pub source_sha256: String,
    pub script_task_id: String,
    pub storyboard_task_id: Option<String>,
    pub render_task_id: Option<String>,
    pub stage: String,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

const SELECT: &str = "SELECT production_id,person_id,title,source_name,source_sha256,script_task_id,storyboard_task_id,render_task_id,stage,status,created_at,updated_at FROM productions";

async fn load(pool: &SqlitePool, person: &str, production: &str) -> Result<Production> {
    let person_id = super::person::resolve(pool, person).await?.person_id;
    sqlx::query_as::<_, Production>(&format!("{SELECT} WHERE production_id=? AND person_id=?"))
        .bind(production)
        .bind(person_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AipError::Usage("当前人物没有该制作记录".into()))
}

async fn touch(pool: &SqlitePool, production: &str, stage: &str, status: &str) -> Result<()> {
    sqlx::query("UPDATE productions SET stage=?,status=?,updated_at=? WHERE production_id=?")
        .bind(stage)
        .bind(status)
        .bind(ids::now_iso())
        .bind(production)
        .execute(pool)
        .await?;
    Ok(())
}

/// 按操作解析已启用的能力。宿主不写死能力 ID，谁提供该操作就用谁。
async fn provider(pool: &SqlitePool, operation: &str) -> Result<String> {
    Ok(super::capability::ensure_provider(pool, operation).await?.0)
}

/// 任务已失败或待人工处理时，把真实原因带出来。
///
/// 直接重跑会被 `task::run` 挡下（"任务状态 Failed 不可运行"），
/// 真实原因就藏在那句话后面了——修因的人看不到该修什么。
fn blocked(info: &super::task::TaskInfo) -> Option<Value> {
    if !matches!(info.state.as_str(), "Failed" | "NeedsHuman") {
        return None;
    }
    let step = info
        .steps
        .iter()
        .find(|s| matches!(s.status.as_str(), "failed" | "needs_human" | "running"));
    let next_action = if info.state == "NeedsHuman" {
        "按 stop_reason 核实后，用 aip task resolve <task-id> <step-id> 回填证据再 resume"
    } else {
        "该任务已失败且不可重跑：按 stop_reason 修因后新建制作记录"
    };
    Some(json!({
        "task_state": info.state,
        "stop_reason": info.stop_reason,
        "failed_step": step.map(|s| json!({
            "step_id": s.step_id,
            "status": s.status,
            "verify_result": s.verify_result,
        })),
        "next_action": next_action,
    }))
}

pub async fn create(
    pool: &SqlitePool,
    root: &Path,
    person: &str,
    source: &Path,
    title: Option<&str>,
    goal: &str,
    max_chars: i64,
) -> Result<Value> {
    super::capability::ensure_person_feature(pool, person, "aip.production").await?;
    let capability_id = provider(pool, "script.propose").await?;
    let p = super::person::resolve(pool, person).await?;
    if source.is_symlink() || !source.is_file() {
        return Err(AipError::Usage("制作来源必须是普通文件".into()));
    }
    let source = source.canonicalize()?;
    let bytes = std::fs::read(&source)?;
    if bytes.trim_ascii().is_empty() || bytes.contains(&0) {
        return Err(AipError::FormatNotAllowed(
            "来源必须是 UTF-8 文本且不能为空".into(),
        ));
    }
    std::str::from_utf8(&bytes)
        .map_err(|_| AipError::FormatNotAllowed("制作来源必须是 UTF-8 文本".into()))?;
    let digest = ids::sha256_hex(&bytes);
    let existing: Option<String> = sqlx::query_scalar(
        "SELECT production_id FROM productions WHERE person_id=? AND source_sha256=? AND status IN ('active','paused') LIMIT 1",
    )
    .bind(&p.person_id)
    .bind(&digest)
    .fetch_optional(pool)
    .await?;
    if let Some(id) = existing {
        return Err(AipError::Conflict(format!(
            "同一来源已有进行中的制作：{id}"
        )));
    }
    let request = json!({
        "operation":"script.propose",
        "inputs":[{"kind":"document","path":format!("in/{}", source.file_name().and_then(|n| n.to_str()).ok_or_else(|| AipError::Usage("来源文件名必须是 UTF-8".into()))?),"sha256":digest}],
        "output_dir":"out",
        "options":{"max_chars":max_chars},
    });
    let steps = [
        super::task::StepSpec {
            kind: "tool".into(),
            name: Some(capability_id.clone()),
            content: Some(request.to_string()),
        },
        super::task::StepSpec {
            kind: "review".into(),
            name: None,
            content: None,
        },
        super::task::StepSpec {
            kind: "deliver".into(),
            name: None,
            content: None,
        },
    ];
    let title = title.unwrap_or("统一制作");
    let task_id = super::task::create(pool, &p.person_id, title, goal, &steps).await?;
    let info = super::task::show(pool, &task_id).await?;
    let step_id = info
        .steps
        .first()
        .map(|s| s.step_id.clone())
        .ok_or_else(|| AipError::Conflict("口播任务缺少工具步骤".into()))?;
    super::task::stage(
        pool,
        root,
        &task_id,
        &step_id,
        &format!(
            "in/{}",
            source
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| AipError::Usage("来源文件名必须是 UTF-8".into()))?
        ),
        &source,
    )
    .await?;
    let state = super::task::run(pool, root, &task_id).await?;
    let production_id = ids::new_id();
    let now = ids::now_iso();
    sqlx::query(
        "INSERT INTO productions(production_id,person_id,title,source_name,source_sha256,script_task_id,storyboard_task_id,render_task_id,stage,status,created_at,updated_at) \
         VALUES(?,?,?,?,?,?,NULL,NULL,'script','active',?,?)",
    )
    .bind(&production_id)
    .bind(&p.person_id)
    .bind(title)
    .bind(source.file_name().and_then(|n| n.to_str()).unwrap_or("source.md"))
    .bind(&digest)
    .bind(&task_id)
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await?;
    crate::services::audit::record(
        pool,
        Some(&task_id),
        Some(&p.person_id),
        "user",
        "production.created",
        json!({"production_id":production_id,"source_sha256":digest,"script_task_id":task_id}),
    )
    .await?;
    Ok(json!({
        "production_id":production_id,
        "script_task_id":task_id,
        "source_sha256":digest,
        "task_state":state,
        "next_action":if state == "ReviewRequired" { "review script" } else { "resume" },
    }))
}

async fn downstream(
    pool: &SqlitePool,
    root: &Path,
    production: &Production,
    operation: &str,
    subtitle_chars: i64,
) -> Result<(String, String)> {
    let request = json!({
        "operation":operation,
        "script_task_id":production.script_task_id,
        "output_dir":"out",
        "options":{"subtitle_chars":subtitle_chars},
    });
    let capability_id = provider(pool, operation).await?;
    let steps = [
        super::task::StepSpec {
            kind: "tool".into(),
            name: Some(capability_id),
            content: Some(request.to_string()),
        },
        super::task::StepSpec {
            kind: "deliver".into(),
            name: None,
            content: None,
        },
    ];
    let task_id = super::task::create(
        pool,
        &production.person_id,
        &format!("{} {}", production.title, operation),
        "production",
        &steps,
    )
    .await?;
    let state = super::task::run(pool, root, &task_id).await?;
    Ok((task_id, state))
}

async fn maybe_storyboard(
    pool: &SqlitePool,
    root: &Path,
    production: &Production,
    subtitle_chars: i64,
) -> Result<Value> {
    if let Some(task_id) = production.storyboard_task_id.clone() {
        let info = super::task::show(pool, &task_id).await?;
        return Ok(json!({"stage":"storyboard","task_id":task_id,"state":info.state}));
    }
    let recording = super::recording::recording(
        pool,
        root,
        &production.person_id,
        &production.script_task_id,
        None,
        None,
    )
    .await?;
    let (task_id, state) =
        downstream(pool, root, production, "storyboard.plan", subtitle_chars).await?;
    sqlx::query("UPDATE productions SET storyboard_task_id=?,stage='render',status='active',updated_at=? WHERE production_id=?")
        .bind(&task_id)
        .bind(ids::now_iso())
        .bind(&production.production_id)
        .execute(pool)
        .await?;
    crate::services::audit::record(
        pool,
        Some(&task_id),
        Some(&production.person_id),
        "user",
        "production.storyboard.ready",
        json!({"production_id":production.production_id,"task_id":task_id,"recording_sha256":recording["recording_sha256"]}),
    )
    .await?;
    Ok(
        json!({"stage":"render","storyboard_task_id":task_id,"storyboard_state":state,"next_action":"resume"}),
    )
}

pub async fn resume(
    pool: &SqlitePool,
    root: &Path,
    person: &str,
    production: &str,
    subtitle_chars: i64,
) -> Result<Value> {
    let p = load(pool, person, production).await?;
    super::capability::ensure_person_feature(pool, &p.person_id, "aip.production").await?;
    if p.status == "completed" {
        return Err(AipError::Conflict("制作已完成".into()));
    }
    match p.stage.as_str() {
        "script" | "narration" => {
            let info = super::task::show(pool, &p.script_task_id).await?;
            if info.state == "Completed" {
                let recording = super::recording::recording(
                    pool,
                    root,
                    &p.person_id,
                    &p.script_task_id,
                    None,
                    None,
                )
                .await;
                match recording {
                    Ok(value) => {
                        touch(pool, &p.production_id, "narration", "active").await?;
                        let next = maybe_storyboard(pool, root, &p, subtitle_chars).await?;
                        let mut value = value;
                        value["next"] = next.clone();
                        return Ok(
                            json!({"production_id":p.production_id,"stage":next["stage"],"recording":value}),
                        );
                    }
                    Err(_) => {
                        touch(pool, &p.production_id, "narration", "active").await?;
                        return Ok(json!({
                            "production_id":p.production_id,
                            "stage":"narration",
                            "next_action":"generate, preview, then accept or reject a narration candidate",
                        }));
                    }
                }
            }
            if let Some(blocked) = blocked(&info) {
                let next_action = blocked["next_action"].clone();
                return Ok(json!({
                    "production_id":p.production_id,
                    "stage":"script",
                    "script_task_id":p.script_task_id,
                    "blocked":blocked,
                    "next_action":next_action,
                }));
            }
            let state = super::task::run(pool, root, &p.script_task_id).await?;
            if state == "ReviewRequired" {
                let script =
                    super::script_review::review(pool, root, &p.script_task_id, None, None).await?;
                return Ok(
                    json!({"production_id":p.production_id,"stage":"script","task_state":state,"script":script}),
                );
            }
            Ok(
                json!({"production_id":p.production_id,"stage":"script","task_state":state,"next_action":"resume"}),
            )
        }
        "storyboard" => {
            let next = maybe_storyboard(pool, root, &p, subtitle_chars).await?;
            Ok(json!({"production_id":p.production_id,"next":next}))
        }
        "render" => {
            let task_id = match p.render_task_id.clone() {
                Some(id) => id,
                None => {
                    let (task_id, _) =
                        downstream(pool, root, &p, "video.render", subtitle_chars).await?;
                    sqlx::query(
                        "UPDATE productions SET render_task_id=?,updated_at=? WHERE production_id=?",
                    )
                    .bind(&task_id)
                    .bind(ids::now_iso())
                    .bind(&p.production_id)
                    .execute(pool)
                    .await?;
                    task_id
                }
            };
            let info = super::task::show(pool, &task_id).await?;
            if info.state == "Completed" {
                touch(pool, &p.production_id, "review", "active").await?;
                return Ok(
                    json!({"production_id":p.production_id,"stage":"review","render_task_id":task_id,"next_action":"review video then export"}),
                );
            }
            if let Some(blocked) = blocked(&info) {
                let next_action = blocked["next_action"].clone();
                return Ok(json!({
                    "production_id":p.production_id,
                    "stage":"render",
                    "render_task_id":task_id,
                    "blocked":blocked,
                    "next_action":next_action,
                }));
            }
            let state = super::task::run(pool, root, &task_id).await?;
            if state == "Completed" {
                touch(pool, &p.production_id, "review", "active").await?;
            }
            Ok(
                json!({"production_id":p.production_id,"stage":"render","task_state":state,"next_action":"resume"}),
            )
        }
        "review" => Ok(
            json!({"production_id":p.production_id,"stage":"review","next_action":"review video then export"}),
        ),
        _ => Err(AipError::Conflict("制作已导出".into())),
    }
}

pub async fn status(pool: &SqlitePool, person: &str, production: &str) -> Result<Value> {
    let p = load(pool, person, production).await?;
    let script = super::task::show(pool, &p.script_task_id).await?;
    let storyboard = match p.storyboard_task_id.as_deref() {
        Some(id) => Some(super::task::show(pool, id).await?),
        None => None,
    };
    let render = match p.render_task_id.as_deref() {
        Some(id) => Some(super::task::show(pool, id).await?),
        None => None,
    };
    Ok(json!({
        "production":p,
        "script_task":script,
        "storyboard_task":storyboard,
        "render_task":render,
    }))
}

pub async fn doctor(pool: &SqlitePool, person: &str, production: &str) -> Result<Value> {
    let p = load(pool, person, production).await?;
    let script_provider = provider(pool, "script.propose").await;
    let script = super::task::show(pool, &p.script_task_id).await?;
    let recording = super::recording::recording(
        pool,
        pool.connect_options()
            .get_filename()
            .parent()
            .unwrap_or(Path::new(".")),
        &p.person_id,
        &p.script_task_id,
        None,
        None,
    )
    .await;
    Ok(json!({
        "production_id":p.production_id,
        "stage":p.stage,
        "provider":match &script_provider { Ok(id) => json!({"ok":true,"capability":id}), Err(e) => json!({"ok":false,"error":e.to_string()}) },
        "script_state":script.state,
        "recording":match recording { Ok(v) => json!({"ok":true,"sha256":v["recording_sha256"]}), Err(e) => json!({"ok":false,"error":e.to_string()}) },
    }))
}

pub async fn export(
    pool: &SqlitePool,
    root: &Path,
    person: &str,
    production: &str,
    output: &Path,
) -> Result<Value> {
    let p = load(pool, person, production).await?;
    if p.stage != "review" && p.stage != "exported" {
        return Err(AipError::Usage("只有成片复核后可导出".into()));
    }
    let task_id = p
        .render_task_id
        .as_ref()
        .ok_or_else(|| AipError::Conflict("缺少渲染任务".into()))?;
    let info = super::task::show(pool, task_id).await?;
    if info.state != "Completed" {
        return Err(AipError::Conflict("渲染任务未完成".into()));
    }
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT step_id,response_json FROM capability_invocations WHERE task_id=? AND state='completed' AND operation='video.render'",
    )
    .bind(task_id)
    .fetch_all(pool)
    .await?;
    for (step_id, raw) in rows {
        let response: super::capability::CapabilityResponse = serde_json::from_str(&raw)?;
        for artifact in response.artifacts {
            if artifact.kind == "video" {
                let dir = super::task::step_dir(root, task_id, &step_id)?;
                let source = dir.join(&artifact.path);
                if output.is_symlink() || output.exists() {
                    return Err(AipError::Conflict("导出文件已存在".into()));
                }
                if let Some(parent) = output.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::copy(&source, output)?;
                touch(pool, &p.production_id, "exported", "completed").await?;
                crate::services::audit::record(
                    pool,
                    Some(task_id),
                    Some(&p.person_id),
                    "user",
                    "production.exported",
                    json!({"production_id":p.production_id,"output":output,"sha256":artifact.sha256}),
                )
                .await?;
                return Ok(
                    json!({"production_id":p.production_id,"path":output,"sha256":artifact.sha256}),
                );
            }
        }
    }
    Err(AipError::ObjectMissing("渲染回执缺少成片".into()))
}

pub async fn list(pool: &SqlitePool, person: &str) -> Result<Value> {
    let person_id = super::person::resolve(pool, person).await?.person_id;
    let rows = sqlx::query_as::<_, Production>(&format!(
        "{SELECT} WHERE person_id=? ORDER BY created_at DESC"
    ))
    .bind(person_id)
    .fetch_all(pool)
    .await?;
    Ok(json!(rows))
}
