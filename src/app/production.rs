//! 制作记录：阶段顺序由能力清单的流水线声明驱动。
//!
//! 宿主不写死阶段名、阶段数与阶段顺序——它只做四件事：
//! 找到这条记录对应的流水线、按声明的顺序推进每个阶段、在人工门前停下、
//! 交付前核对产物摘要。换个能力换个顺序，宿主不改。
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
    /// 流水线名：由能力声明。
    pub pipeline: Option<String>,
    /// 提供方能力 ID：由能力声明。
    pub capability: Option<String>,
    pub provider_manifest_sha256: Option<String>,
    /// 当前阶段 id：由能力声明。
    pub stage: Option<String>,
    pub status: String,
    /// 创建时的选项（JSON 文本）：继续推进时用回当初的值。
    pub options: String,
    pub created_at: String,
    pub updated_at: String,
}

/// 一个阶段在本次制作里的状态。
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct StageRecord {
    pub stage_id: String,
    pub ordinal: i64,
    pub operation: String,
    pub task_id: Option<String>,
    /// pending：未开始；running：在跑；review：等人审；completed：完成；failed：失败。
    pub state: String,
}

const SELECT: &str = "SELECT production_id,person_id,title,source_name,source_sha256,pipeline,capability,provider_manifest_sha256,stage,status,options,created_at,updated_at FROM productions";

async fn load(pool: &SqlitePool, person: &str, production: &str) -> Result<Production> {
    let person_id = super::person::resolve(pool, person).await?.person_id;
    sqlx::query_as::<_, Production>(&format!("{SELECT} WHERE production_id=? AND person_id=?"))
        .bind(production)
        .bind(person_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AipError::Usage("当前人物没有该制作记录".into()))
}

async fn stages(pool: &SqlitePool, production: &str) -> Result<Vec<StageRecord>> {
    Ok(sqlx::query_as::<_, StageRecord>(
        "SELECT stage_id,ordinal,operation,task_id,state FROM production_stages WHERE production_id=? ORDER BY ordinal",
    )
    .bind(production)
    .fetch_all(pool)
    .await?)
}

async fn touch(
    pool: &SqlitePool,
    production: &str,
    stage: Option<&str>,
    status: &str,
) -> Result<()> {
    sqlx::query("UPDATE productions SET stage=?,status=?,updated_at=? WHERE production_id=?")
        .bind(stage)
        .bind(status)
        .bind(ids::now_iso())
        .bind(production)
        .execute(pool)
        .await?;
    Ok(())
}

async fn set_stage(
    pool: &SqlitePool,
    production: &str,
    stage_id: &str,
    task_id: Option<&str>,
    state: &str,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO production_stages(production_id,stage_id,ordinal,operation,task_id,state,updated_at) \
         VALUES(?,?,0,'',?,?,?) ON CONFLICT(production_id,stage_id) DO UPDATE SET task_id=excluded.task_id,state=excluded.state,updated_at=excluded.updated_at",
    )
    .bind(production)
    .bind(stage_id)
    .bind(task_id)
    .bind(state)
    .bind(ids::now_iso())
    .execute(pool)
    .await?;
    Ok(())
}

async fn fingerprint(pool: &SqlitePool, id: &str) -> Result<String> {
    Ok(sqlx::query_scalar(
        "SELECT manifest_sha256 FROM capability_installations WHERE capability_id=?",
    )
    .bind(id)
    .fetch_one(pool)
    .await?)
}

/// 旧记录只在证据一致时恢复。列表、详情和诊断不改写历史。
async fn pipeline_of(pool: &SqlitePool, p: &Production) -> Result<super::pipeline::Pipeline> {
    let rows = stages(pool, &p.production_id).await?;
    let mut candidates = super::pipeline::available(pool, Some(&p.person_id)).await?;
    let history: Vec<(String, Option<String>)> = if p.provider_manifest_sha256.is_none() {
        sqlx::query_as("SELECT DISTINCT i.capability_id,json_extract(t.input_version,'$.manifest_sha256') FROM production_stages s JOIN capability_invocations i ON i.task_id=s.task_id JOIN task_steps t ON t.task_id=i.task_id AND t.step_id=i.step_id WHERE s.production_id=?")
            .bind(&p.production_id).fetch_all(pool).await?
    } else {
        Vec::new()
    };
    candidates.retain(|flow| {
        p.pipeline.as_ref().is_none_or(|n| n == &flow.name)
            && p.capability
                .as_ref()
                .is_none_or(|id| id == &flow.capability)
            && history.iter().all(|(id, _)| id == &flow.capability)
            && rows.iter().all(|row| {
                flow.stage(&row.stage_id).is_some_and(|stage| {
                    stage.ordinal as i64 == row.ordinal
                        && (row.operation.is_empty() || row.operation == stage.operation)
                })
            })
    });
    if candidates.len() != 1 || (p.capability.is_none() && history.is_empty() && rows.is_empty()) {
        return Err(AipError::Conflict(format!(
            "无法唯一恢复原流水线 {}:{}，请检查原能力、阶段、授权与人物加载状态",
            p.capability.as_deref().unwrap_or("?"),
            p.pipeline.as_deref().unwrap_or("?")
        )));
    }
    let flow = candidates.pop().unwrap();
    let hash = fingerprint(pool, &flow.capability).await?;
    if p.provider_manifest_sha256
        .iter()
        .chain(history.iter().filter_map(|(_, h)| h.as_ref()))
        .any(|h| h != &hash)
    {
        return Err(AipError::Conflict(format!(
            "{} 清单已变更，请恢复原版本后再继续",
            flow.capability
        )));
    }
    Ok(flow)
}

/// 按声明补齐阶段行：旧记录只留了跑过的阶段。
async fn ensure_stages(
    pool: &SqlitePool,
    p: &Production,
    pipeline: &super::pipeline::Pipeline,
) -> Result<Vec<StageRecord>> {
    let mut rows = stages(pool, &p.production_id).await?;
    for stage in &pipeline.stages {
        if rows.iter().any(|r| r.stage_id == stage.id) {
            continue;
        }
        sqlx::query(
            "INSERT INTO production_stages(production_id,stage_id,ordinal,operation,task_id,state,updated_at) \
             VALUES(?,?,?,?,NULL,'pending',?)",
        )
        .bind(&p.production_id)
        .bind(&stage.id)
        .bind(stage.ordinal as i64)
        .bind(&stage.operation)
        .bind(ids::now_iso())
        .execute(pool)
        .await?;
    }
    rows = stages(pool, &p.production_id).await?;
    Ok(rows)
}

/// 当前阶段：第一个还没完成的阶段；都完成了就是最后一个（待交付）。
///
/// 「完成」以任务状态为准：人接受了口播，任务就完成了，阶段行可能还没跟上——
/// 状态面板不能还停在「待审核」。
async fn current_stage<'a>(
    pool: &SqlitePool,
    pipeline: &'a super::pipeline::Pipeline,
    rows: &[StageRecord],
) -> Result<Option<&'a super::pipeline::Stage>> {
    for stage in &pipeline.stages {
        let row = rows.iter().find(|r| r.stage_id == stage.id);
        if !stage_completed(pool, row).await? {
            return Ok(Some(stage));
        }
    }
    Ok(pipeline.stages.last())
}

/// 一个阶段是不是已经做完：阶段行说了算，阶段行没跟上时看任务状态。
async fn stage_completed(pool: &SqlitePool, row: Option<&StageRecord>) -> Result<bool> {
    let Some(row) = row else {
        return Ok(false);
    };
    if row.state == "completed" {
        return Ok(true);
    }
    let Some(task_id) = row.task_id.as_deref() else {
        return Ok(false);
    };
    Ok(super::task::show(pool, task_id).await?.state == "Completed")
}

/// 阶段的任务状态映射到阶段状态。
fn stage_state(task_state: &str) -> &'static str {
    match task_state {
        "Completed" => "completed",
        "Failed" | "Cancelled" => "failed",
        "ReviewRequired" | "NeedsHuman" => "review",
        _ => "running",
    }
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

/// 阶段声明里的人工门：能力清单说了算。
fn review_needed(stage: &super::pipeline::Stage) -> bool {
    stage.review
}

/// 逐阶段说明：叫什么、到哪一步了、还缺什么上游材料。
async fn described_stages(
    pool: &SqlitePool,
    root: &Path,
    p: &Production,
    pipeline: &super::pipeline::Pipeline,
    rows: &[StageRecord],
) -> Vec<Value> {
    let mut described = Vec::new();
    for stage in &pipeline.stages {
        let row = rows.iter().find(|r| r.stage_id == stage.id);
        let source = source_stage(pipeline, stage);
        let source_task = source
            .and_then(|id| rows.iter().find(|r| r.stage_id == id))
            .and_then(|r| r.task_id.clone());
        let (_, missing) = super::stage_context::collect(
            pool,
            root,
            &p.person_id,
            source_task.as_deref(),
            &stage.context,
        )
        .await;
        described.push(json!({
            "stage_id": stage.id,
            "ordinal": stage.ordinal,
            "operation": stage.operation,
            "title": stage.title,
            "state": row.map(|r| r.state.clone()).unwrap_or_else(|| "pending".into()),
            "task_id": row.and_then(|r| r.task_id.clone()),
            "context_task_id": source_task,
            "needs": Value::Array(missing),
        }));
    }
    described
}

/// 记录对外的样子：记录 + 阶段列表 + 当前阶段还缺什么。
async fn view(pool: &SqlitePool, root: &Path, p: &Production) -> Result<Value> {
    let mut value = serde_json::to_value(p)?;
    value["options"] = serde_json::from_str(&p.options).unwrap_or_else(|_| json!({}));
    let rows = stages(pool, &p.production_id).await?;
    let resolved = pipeline_of(pool, p).await;
    if let Ok(pipeline) = resolved {
        value["stages"] = Value::Array(described_stages(pool, root, p, &pipeline, &rows).await);
        if let Some(stage) = current_stage(pool, &pipeline, &rows).await? {
            let source = source_stage(&pipeline, stage);
            let source_task = source
                .and_then(|id| rows.iter().find(|r| r.stage_id == id))
                .and_then(|r| r.task_id.clone());
            let (_, missing) = super::stage_context::collect(
                pool,
                root,
                &p.person_id,
                source_task.as_deref(),
                &stage.context,
            )
            .await;
            value["current_stage"] = json!(stage.id);
            value["needs"] = Value::Array(missing);
            value["context_task_id"] = match source_task {
                Some(task) => json!(task),
                None => Value::Null,
            };
        }
    } else {
        value["provider_error"] = json!(resolved.unwrap_err().to_string());
        value["stages"] = serde_json::to_value(&rows)?;
    }
    Ok(value)
}

/// 上游阶段：声明里写了 from 就用它，没写就是上一个阶段。
fn source_stage(
    pipeline: &super::pipeline::Pipeline,
    stage: &super::pipeline::Stage,
) -> Option<String> {
    if let Some(from) = &stage.from {
        return Some(from.clone());
    }
    let index = pipeline.stages.iter().position(|s| s.id == stage.id)?;
    if index == 0 {
        return None;
    }
    Some(pipeline.stages[index - 1].id.clone())
}

/// 阶段请求：能力协议里的通用形状。
///
/// 阶段 id 与上游任务 id 都是声明带来的，宿主不猜业务参数。
fn request(
    stage: &super::pipeline::Stage,
    from_task: Option<&str>,
    inputs: Vec<Value>,
    options: Value,
) -> Value {
    let mut value = json!({
        "operation": stage.operation,
        "stage": stage.id,
        "output_dir": "out",
        "options": options,
    });
    if !inputs.is_empty() {
        value["inputs"] = Value::Array(inputs);
    }
    if let Some(task) = from_task {
        value["from_task_id"] = json!(task);
    }
    value
}

pub async fn create(
    pool: &SqlitePool,
    root: &Path,
    person: &str,
    source: &Path,
    title: Option<&str>,
    goal: &str,
    max_chars: i64,
    subtitle_chars: i64,
    wanted: Option<&str>,
) -> Result<Value> {
    super::capability::ensure_person_feature(pool, person, "aip.production").await?;
    let p = super::person::resolve(pool, person).await?;
    let pipeline = super::pipeline::select(
        super::pipeline::available(pool, Some(&p.person_id)).await?,
        wanted,
    )?;
    let fingerprint = fingerprint(pool, &pipeline.capability).await?;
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
    let production_id = ids::new_id();
    let now = ids::now_iso();
    sqlx::query(
        "INSERT INTO productions(production_id,person_id,title,source_name,source_sha256,pipeline,capability,provider_manifest_sha256,stage,status,options,created_at,updated_at) \
         VALUES(?,?,?,?,?,?,?,?,?,'active',?,?,?)",
    )
    .bind(&production_id)
    .bind(&p.person_id)
    .bind(title.unwrap_or("统一制作"))
    .bind(source.file_name().and_then(|n| n.to_str()).unwrap_or("source.md"))
    .bind(&digest)
    .bind(&pipeline.name)
    .bind(&pipeline.capability)
    .bind(&fingerprint)
    .bind(&pipeline.entry().id)
    .bind(options_text(max_chars, subtitle_chars))
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await?;
    for stage in &pipeline.stages {
        sqlx::query(
            "INSERT INTO production_stages(production_id,stage_id,ordinal,operation,task_id,state,updated_at) \
             VALUES(?,?,?,?,NULL,'pending',?)",
        )
        .bind(&production_id)
        .bind(&stage.id)
        .bind(stage.ordinal as i64)
        .bind(&stage.operation)
        .bind(ids::now_iso())
        .execute(pool)
        .await?;
    }
    crate::services::audit::record(
        pool,
        None,
        Some(&p.person_id),
        "user",
        "production.created",
        json!({"production_id":production_id,"source_sha256":digest,"pipeline":pipeline.name}),
    )
    .await?;
    let record = load(pool, person, &production_id).await?;
    let mut out = advance(
        pool,
        root,
        &record,
        &pipeline,
        json!({"max_chars": max_chars, "subtitle_chars": subtitle_chars}),
        Some(&source),
        goal,
    )
    .await?;
    out["production_id"] = json!(production_id);
    out["source_sha256"] = json!(digest);
    out["pipeline"] = json!(pipeline.name);
    Ok(out)
}

/// 推进：按声明的阶段顺序往前跑，停在人工门前。
async fn advance(
    pool: &SqlitePool,
    root: &Path,
    record: &Production,
    pipeline: &super::pipeline::Pipeline,
    options: Value,
    source_file: Option<&Path>,
    goal: &str,
) -> Result<Value> {
    let rows = ensure_stages(pool, record, pipeline).await?;
    let mut index = 0usize;
    loop {
        let Some(stage) = pipeline.stages.get(index).cloned() else {
            return Ok(json!({
                "production_id": record.production_id,
                "stages": stages(pool, &record.production_id).await?,
                "next_action": "export",
            }));
        };
        index += 1;
        let row = rows
            .iter()
            .find(|r| r.stage_id == stage.id)
            .cloned()
            .unwrap_or(StageRecord {
                stage_id: stage.id.clone(),
                ordinal: stage.ordinal as i64,
                operation: stage.operation.clone(),
                task_id: None,
                state: "pending".into(),
            });
        // 上游材料取自声明指定的阶段。
        let upstream = source_stage(pipeline, &stage);
        let source_task = upstream
            .and_then(|id| rows.iter().find(|r| r.stage_id == id))
            .and_then(|r| r.task_id.clone());
        if let Some(task_id) = &row.task_id {
            let info = super::task::show(pool, task_id).await?;
            match info.state.as_str() {
                "Completed" => {
                    // 人已经做完这一步（例如接受了口播）：记下完成，往下一阶段走。
                    // 这一步不花掉这次「继续」——它是人干的，不是这次推进干的。
                    set_stage(
                        pool,
                        &record.production_id,
                        &stage.id,
                        Some(task_id),
                        "completed",
                    )
                    .await?;
                    touch(pool, &record.production_id, Some(&stage.id), "active").await?;
                    continue;
                }
                "ReviewRequired" | "NeedsHuman" => {
                    let rows = stages(pool, &record.production_id).await?;
                    return Ok(json!({
                        "production_id": record.production_id,
                        "stage": stage.id,
                        "task_id": task_id,
                        "task_state": info.state,
                        "stages": rows,
                        "next_action": "review",
                    }));
                }
                "Failed" | "Cancelled" => {
                    let blocked = blocked(&info);
                    let rows = stages(pool, &record.production_id).await?;
                    return Ok(json!({
                        "production_id": record.production_id,
                        "stage": stage.id,
                        "task_id": task_id,
                        "blocked": blocked,
                        "stages": rows,
                        "next_action": blocked
                            .as_ref()
                            .and_then(|b| b.get("next_action").cloned())
                            .unwrap_or_else(|| json!("按 stop_reason 修因后新建制作记录")),
                    }));
                }
                _ => {
                    // 还能跑：跑它。
                    let state = super::task::run(pool, root, task_id).await?;
                    set_stage(
                        pool,
                        &record.production_id,
                        &stage.id,
                        Some(task_id),
                        stage_state(&state),
                    )
                    .await?;
                    touch(pool, &record.production_id, Some(&stage.id), "active").await?;
                    if state == "Completed" {
                        return after_stage(pool, record, pipeline, &stage).await;
                    }
                    let rows = stages(pool, &record.production_id).await?;
                    return Ok(json!({
                        "production_id": record.production_id,
                        "stage": stage.id,
                        "task_id": task_id,
                        "task_state": state,
                        "stages": rows,
                        "next_action": "resume",
                    }));
                }
            }
        }
        // 还没起过的阶段：先看上游材料齐不齐。
        let (_, missing) = super::stage_context::collect(
            pool,
            root,
            &record.person_id,
            source_task.as_deref(),
            &stage.context,
        )
        .await;
        if !missing.is_empty() {
            let rows = stages(pool, &record.production_id).await?;
            return Ok(json!({
                "production_id": record.production_id,
                "stage": stage.id,
                "needs": missing,
                "context_task_id": source_task,
                "stages": rows,
                "next_action": "prepare the missing context, then resume",
            }));
        }
        // 入口阶段带来源文档；后面的阶段带上游任务。
        let inputs = if source_task.is_none() && pipeline.entry().id == stage.id {
            vec![json!({
                "kind": "document",
                "path": format!("in/{}", source_name(record)?),
                "sha256": record.source_sha256,
            })]
        } else {
            Vec::new()
        };
        let content = request(&stage, source_task.as_deref(), inputs, options.clone());
        let capability_id = pipeline.capability.clone();
        let mut steps = vec![super::task::StepSpec {
            kind: "tool".into(),
            name: Some(capability_id),
            content: Some(content.to_string()),
        }];
        if review_needed(&stage) {
            steps.push(super::task::StepSpec {
                kind: "review".into(),
                name: None,
                content: None,
            });
        }
        steps.push(super::task::StepSpec {
            kind: "deliver".into(),
            name: None,
            content: None,
        });
        let title = format!("{} {}", record.title, stage.id);
        let create_task = super::task::create(pool, &record.person_id, &title, goal, &steps);
        let task_id = if let Some(parent) = source_task
            .as_ref()
            .or_else(|| rows.iter().find_map(|r| r.task_id.as_ref()))
        {
            super::work_thread::scope(
                super::work_thread::Origin::Task(parent.clone()),
                create_task,
            )
            .await?
        } else {
            create_task.await?
        };
        if let Some(path) = source_file {
            // 入口阶段：来源文档放进任务目录，能力按相对路径读它。
            let info = super::task::show(pool, &task_id).await?;
            let step_id = info
                .steps
                .first()
                .map(|s| s.step_id.clone())
                .ok_or_else(|| AipError::Conflict("阶段任务缺少工具步骤".into()))?;
            super::task::stage(
                pool,
                root,
                &task_id,
                &step_id,
                &format!("in/{}", record.source_name),
                path,
            )
            .await?;
        }
        let state = super::task::run(pool, root, &task_id).await?;
        set_stage(
            pool,
            &record.production_id,
            &stage.id,
            Some(&task_id),
            stage_state(&state),
        )
        .await?;
        touch(pool, &record.production_id, Some(&stage.id), "active").await?;
        match state.as_str() {
            "Completed" => return after_stage(pool, record, pipeline, &stage).await,
            "ReviewRequired" | "NeedsHuman" => {
                let rows = stages(pool, &record.production_id).await?;
                return Ok(json!({
                    "production_id": record.production_id,
                    "stage": stage.id,
                    "task_id": task_id,
                    "task_state": state,
                    "stages": rows,
                    "next_action": "review",
                }));
            }
            "Failed" | "Cancelled" => {
                let info = super::task::show(pool, &task_id).await?;
                let blocked = blocked(&info);
                let rows = stages(pool, &record.production_id).await?;
                return Ok(json!({
                    "production_id": record.production_id,
                    "stage": stage.id,
                    "task_id": task_id,
                    "blocked": blocked,
                    "stages": rows,
                    "next_action": "按 stop_reason 修因后新建制作记录",
                }));
            }
            _ => {
                let rows = stages(pool, &record.production_id).await?;
                return Ok(json!({
                    "production_id": record.production_id,
                    "stage": stage.id,
                    "task_id": task_id,
                    "task_state": state,
                    "stages": rows,
                    "next_action": "resume",
                }));
            }
        }
    }
}

fn next_stage<'a>(
    pipeline: &'a super::pipeline::Pipeline,
    stage: &super::pipeline::Stage,
) -> Option<&'a super::pipeline::Stage> {
    let index = pipeline.stages.iter().position(|s| s.id == stage.id)?;
    pipeline.stages.get(index + 1)
}

/// 一个阶段跑完后的落点。
///
/// 一次推进只走一步：下一步由人再点一次「继续」——阶段之间也是人工节奏。
/// 最后一步跑完就是待交付：导出本身就是交付前的那次人工确认。
async fn after_stage(
    pool: &SqlitePool,
    record: &Production,
    pipeline: &super::pipeline::Pipeline,
    stage: &super::pipeline::Stage,
) -> Result<Value> {
    let rows = stages(pool, &record.production_id).await?;
    match next_stage(pipeline, stage) {
        Some(next) => {
            touch(pool, &record.production_id, Some(&next.id), "active").await?;
            Ok(json!({
                "production_id": record.production_id,
                "stage": next.id,
                "stages": rows,
                "next_action": "resume",
            }))
        }
        None => {
            touch(pool, &record.production_id, Some(&stage.id), "active").await?;
            Ok(json!({
                "production_id": record.production_id,
                "stage": stage.id,
                "stages": rows,
                "next_action": "export",
            }))
        }
    }
}

fn source_name(record: &Production) -> Result<&str> {
    Ok(record.source_name.as_str())
}

pub async fn resume(
    pool: &SqlitePool,
    root: &Path,
    person: &str,
    production: &str,
    max_chars: Option<i64>,
    subtitle_chars: Option<i64>,
) -> Result<Value> {
    let p = load(pool, person, production).await?;
    super::capability::ensure_person_feature(pool, &p.person_id, "aip.production").await?;
    if p.status == "completed" {
        return Err(AipError::Conflict("制作已完成".into()));
    }
    let pipeline = pipeline_of(pool, &p).await?;
    if p.provider_manifest_sha256.is_none() {
        sqlx::query("UPDATE productions SET pipeline=?, capability=?, provider_manifest_sha256=? WHERE production_id=? AND provider_manifest_sha256 IS NULL")
            .bind(&pipeline.name).bind(&pipeline.capability).bind(fingerprint(pool,&pipeline.capability).await?)
            .bind(&p.production_id).execute(pool).await?;
    }
    let options = merged_options(&p.options, max_chars, subtitle_chars);
    advance(pool, root, &p, &pipeline, options, None, "production").await
}

/// 制作选项：默认用记录里存的，调用方给了就以调用方为准。
fn merged_options(stored: &str, max_chars: Option<i64>, subtitle_chars: Option<i64>) -> Value {
    let mut options: Value = serde_json::from_str(stored).unwrap_or_else(|_| json!({}));
    if !options.is_object() {
        options = json!({});
    }
    if let Some(n) = max_chars {
        options["max_chars"] = json!(n);
    }
    if let Some(n) = subtitle_chars {
        options["subtitle_chars"] = json!(n);
    }
    options
}

fn options_text(max_chars: i64, subtitle_chars: i64) -> String {
    json!({"max_chars": max_chars, "subtitle_chars": subtitle_chars}).to_string()
}

pub async fn status(
    pool: &SqlitePool,
    root: &Path,
    person: &str,
    production: &str,
) -> Result<Value> {
    let p = load(pool, person, production).await?;
    let value = view(pool, root, &p).await?;
    Ok(json!({"production": value}))
}

pub async fn doctor(
    pool: &SqlitePool,
    root: &Path,
    person: &str,
    production: &str,
) -> Result<Value> {
    let p = load(pool, person, production).await?;
    let pipeline = pipeline_of(pool, &p).await?;
    let rows = stages(pool, &p.production_id).await?;
    let stage = current_stage(pool, &pipeline, &rows).await?;
    let provider = match stage {
        Some(_) => json!({"ok":true,"capability":pipeline.capability}),
        None => json!({"ok": false, "error": "没有阶段"}),
    };
    // 每个阶段缺什么上游材料：逐阶段报，别让人猜。
    let mut needs: Vec<Value> = Vec::new();
    for stage in &pipeline.stages {
        let upstream = source_stage(&pipeline, stage);
        let upstream_task = upstream
            .and_then(|id| rows.iter().find(|r| r.stage_id == id))
            .and_then(|r| r.task_id.clone());
        let (_, missing) = super::stage_context::collect(
            pool,
            root,
            &p.person_id,
            upstream_task.as_deref(),
            &stage.context,
        )
        .await;
        if !missing.is_empty() {
            needs.push(json!({"stage_id": stage.id, "missing": missing}));
        }
    }
    Ok(json!({
        "production_id": p.production_id,
        "pipeline": pipeline.name,
        "stage": stage.map(|s| s.id.clone()),
        "provider": provider,
        "needs": needs,
        "stages": rows,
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
    let pipeline = pipeline_of(pool, &p).await?;
    let rows = stages(pool, &p.production_id).await?;
    let stage = pipeline
        .stages
        .last()
        .ok_or_else(|| AipError::Conflict("流水线没有阶段".into()))?;
    let row = rows
        .iter()
        .find(|r| r.stage_id == stage.id)
        .ok_or_else(|| AipError::Conflict("最后的阶段还没跑".into()))?;
    if row.state != "completed" {
        return Err(AipError::Usage("只有最后的阶段完成后才能导出".into()));
    }
    let task_id = row
        .task_id
        .as_ref()
        .ok_or_else(|| AipError::Conflict("缺少交付任务".into()))?;
    let info = super::task::show(pool, task_id).await?;
    if info.state != "Completed" {
        return Err(AipError::Conflict("交付任务未完成".into()));
    }
    let records: Vec<(String, String)> = sqlx::query_as(
        "SELECT step_id,response_json FROM capability_invocations WHERE task_id=? AND state='completed' AND operation=?",
    )
    .bind(task_id)
    .bind(&stage.operation)
    .fetch_all(pool)
    .await?;
    for (step_id, raw) in records {
        let response: super::capability::CapabilityResponse = serde_json::from_str(&raw)?;
        for artifact in response.artifacts {
            let wanted = match &stage.artifact {
                Some(kind) => &artifact.kind == kind,
                None => true,
            };
            if !wanted {
                continue;
            }
            let dir = super::task::step_dir(root, task_id, &step_id)?;
            let source = dir.join(&artifact.path);
            if output.is_symlink() || output.exists() {
                return Err(AipError::Conflict("导出文件已存在".into()));
            }
            if let Some(parent) = output.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::copy(&source, output)?;
            touch(pool, &p.production_id, Some(&stage.id), "completed").await?;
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
    Err(AipError::ObjectMissing("交付回执里没有可用产物".into()))
}

pub async fn list(pool: &SqlitePool, root: &Path, person: &str) -> Result<Value> {
    let person_id = super::person::resolve(pool, person).await?.person_id;
    let rows = sqlx::query_as::<_, Production>(&format!(
        "{SELECT} WHERE person_id=? ORDER BY created_at DESC"
    ))
    .bind(person_id)
    .fetch_all(pool)
    .await?;
    let mut out = Vec::new();
    for row in rows {
        let stage_rows = stages(pool, &row.production_id).await?;
        let mut value = serde_json::to_value(&row)?;
        value["options"] = serde_json::from_str(&row.options).unwrap_or_else(|_| json!({}));
        value["stages"] = match pipeline_of(pool, &row).await {
            Ok(pipeline) => {
                Value::Array(described_stages(pool, root, &row, &pipeline, &stage_rows).await)
            }
            Err(e) => {
                value["provider_error"] = json!(e.to_string());
                serde_json::to_value(&stage_rows)?
            }
        };
        out.push(value);
    }
    Ok(Value::Array(out))
}
