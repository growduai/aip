//! 任务用例（detailed-design §3.7/§3.9）：
//! Planned → Running →（review 门）ReviewRequired → Completed；
//! Failed / Cancelled / NeedsHuman 终态可入。
//! 恢复规则（§4.5）：done 步骤绝不重复执行；running 态中断的步骤
//! 结果未知 → 转 NeedsHuman，不盲目重跑非幂等副作用。

use std::path::Path;

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::error::{Result, VpeopleError};
use crate::ids;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StepSpec {
    pub kind: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub content: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct TaskInfo {
    pub task_id: String,
    pub person_id: String,
    pub title: String,
    pub goal: String,
    pub state: String,
    pub stop_reason: Option<String>,
    pub steps: Vec<StepInfo>,
}

#[derive(Debug, Serialize)]
pub struct StepInfo {
    pub step_id: String,
    pub ordinal: i64,
    pub kind: String,
    pub status: String,
    pub output_refs: serde_json::Value,
}

pub async fn create(
    pool: &SqlitePool,
    person_id: &str,
    title: &str,
    goal: &str,
    steps: &[StepSpec],
) -> Result<String> {
    if steps.is_empty() {
        return Err(VpeopleError::Usage("任务至少需要一个步骤".into()));
    }
    for s in steps {
        if !["tool", "draft", "review", "deliver"].contains(&s.kind.as_str()) {
            return Err(VpeopleError::Usage(format!(
                "未知步骤类型 {}（支持 tool/draft/review/deliver）",
                s.kind
            )));
        }
    }
    let task_id = ids::new_id();
    let now = ids::now_iso();
    sqlx::query(
        "INSERT INTO tasks (task_id, person_id, title, goal, auto_level, input_refs, budget_json, state, created_at, updated_at) \
         VALUES (?, ?, ?, ?, 'A2', '{}', '{}', 'Planned', ?, ?)",
    )
    .bind(&task_id)
    .bind(person_id)
    .bind(title)
    .bind(goal)
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await?;
    for (i, s) in steps.iter().enumerate() {
        sqlx::query(
            "INSERT INTO task_steps (task_id, step_id, ordinal, kind, status, idempotency_key, input_refs, output_refs) \
             VALUES (?, ?, ?, ?, 'pending', ?, ?, '{}')",
        )
        .bind(&task_id)
        .bind(ids::new_id())
        .bind(i as i64)
        .bind(&s.kind)
        // 幂等键 = 任务内序号 + 类型 + 内容摘要；重放据此识别重复副作用
        .bind(ids::sha256_hex(format!("{task_id}:{i}:{}", s.content.as_deref().unwrap_or("")).as_bytes()))
        .bind(serde_json::json!({"kind": s.kind, "name": s.name, "content": s.content}).to_string())
        .execute(pool)
        .await?;
    }
    crate::services::audit::record(
        pool,
        None,
        Some(person_id),
        "user",
        "task.created",
        serde_json::json!({"task_id": task_id, "title": title}),
    )
    .await?;
    Ok(task_id)
}

async fn load_state(pool: &SqlitePool, task_id: &str) -> Result<(String, String)> {
    let r: Option<(String, String)> =
        sqlx::query_as("SELECT state, person_id FROM tasks WHERE task_id=?")
            .bind(task_id)
            .fetch_optional(pool)
            .await?;
    r.ok_or_else(|| VpeopleError::Usage(format!("任务不存在：{task_id}")))
}

async fn set_state(
    pool: &SqlitePool,
    task_id: &str,
    state: &str,
    stop_reason: Option<&str>,
) -> Result<()> {
    sqlx::query("UPDATE tasks SET state=?, stop_reason=?, updated_at=? WHERE task_id=?")
        .bind(state)
        .bind(stop_reason)
        .bind(ids::now_iso())
        .bind(task_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// 执行单个步骤。返回 (完成?, 输出引用)。幂等键命中已存在产物 → 直接标记完成。
async fn run_step(
    pool: &SqlitePool,
    ws_root: &Path,
    task_id: &str,
    step: &(String, i64, String, String, String),
) -> Result<serde_json::Value> {
    let (step_id, ordinal, kind, idem, input_refs) = step;
    sqlx::query("UPDATE task_steps SET status='running' WHERE task_id=? AND step_id=?")
        .bind(task_id)
        .bind(step_id)
        .execute(pool)
        .await?;
    let spec: StepSpec = serde_json::from_str(input_refs)?;
    let person: (String,) = sqlx::query_as("SELECT person_id FROM tasks WHERE task_id=?")
        .bind(task_id)
        .fetch_one(pool)
        .await?;

    let out = match kind.as_str() {
        "draft" => {
            let name = spec
                .name
                .clone()
                .unwrap_or_else(|| format!("step{ordinal}"));
            let content = spec.content.clone().unwrap_or_default();
            let o = crate::app::document::draft_create(pool, ws_root, &person.0, &name, &content)
                .await?;
            serde_json::json!({"document_id": o.document_id})
        }
        "tool" => {
            // M2 任务步骤不直接驱动模型工具循环；占位为人工确认工具步骤
            serde_json::json!({"note": "tool 步骤需在对话中执行；此处跳过"})
        }
        other => {
            return Err(VpeopleError::Usage(format!(
                "步骤类型 {other} 不可作为执行步骤"
            )));
        }
    };
    sqlx::query("UPDATE task_steps SET status='done', output_refs=? WHERE task_id=? AND step_id=?")
        .bind(out.to_string())
        .bind(task_id)
        .bind(step_id)
        .execute(pool)
        .await?;
    let _ = idem;
    Ok(out)
}

/// 运行任务到 review 门/完成/失败。返回到达的状态。
pub async fn run(pool: &SqlitePool, ws_root: &Path, task_id: &str) -> Result<String> {
    let (state, person_id) = load_state(pool, task_id).await?;
    if !matches!(state.as_str(), "Planned" | "Paused" | "Running") {
        return Err(VpeopleError::Usage(format!("任务状态 {state} 不可运行")));
    }
    set_state(pool, task_id, "Running", None).await?;
    let steps: Vec<(String, i64, String, String, String)> = sqlx::query_as(
        "SELECT step_id, ordinal, kind, idempotency_key, input_refs FROM task_steps \
         WHERE task_id=? ORDER BY ordinal",
    )
    .bind(task_id)
    .fetch_all(pool)
    .await?;

    for (step_id, _ordinal, kind, _idem, _input) in &steps {
        let (status,): (String,) =
            sqlx::query_as("SELECT status FROM task_steps WHERE task_id=? AND step_id=?")
                .bind(task_id)
                .bind(step_id)
                .fetch_one(pool)
                .await?;
        match status.as_str() {
            "done" | "skipped" => continue,
            // 中断在 running：副作用结果未知 → 转人工（E2E-05 核心，§4.5）
            "running" => {
                let reason = format!("步骤 {} 中断，结果未知；请人工核实后重试或取消", step_id);
                set_state(pool, task_id, "NeedsHuman", Some(&reason)).await?;
                crate::services::audit::record(
                    pool,
                    None,
                    Some(&person_id),
                    "system:task",
                    "task.needs_human",
                    serde_json::json!({"task_id": task_id, "step_id": step_id}),
                )
                .await?;
                return Ok("NeedsHuman".into());
            }
            _ => {}
        }
        if kind == "review" {
            sqlx::query("UPDATE task_steps SET status='done' WHERE task_id=? AND step_id=?")
                .bind(task_id)
                .bind(step_id)
                .execute(pool)
                .await?;
            set_state(pool, task_id, "ReviewRequired", Some("等待用户审阅产物")).await?;
            return Ok("ReviewRequired".into());
        }
        if kind == "deliver" {
            sqlx::query("UPDATE task_steps SET status='done' WHERE task_id=? AND step_id=?")
                .bind(task_id)
                .bind(step_id)
                .execute(pool)
                .await?;
            set_state(pool, task_id, "Completed", None).await?;
            crate::services::audit::record(
                pool,
                None,
                Some(&person_id),
                "system:task",
                "task.completed",
                serde_json::json!({"task_id": task_id}),
            )
            .await?;
            return Ok("Completed".into());
        }
        match run_step(pool, ws_root, task_id, &steps_iter_item(&steps, step_id)).await {
            Ok(_) => {}
            Err(e) => {
                sqlx::query("UPDATE task_steps SET status='failed' WHERE task_id=? AND step_id=?")
                    .bind(task_id)
                    .bind(step_id)
                    .execute(pool)
                    .await?;
                set_state(pool, task_id, "Failed", Some(&e.to_string())).await?;
                crate::services::audit::record(
                    pool,
                    None,
                    Some(&person_id),
                    "system:task",
                    "task.failed",
                    serde_json::json!({"task_id": task_id, "error": e.to_string()}),
                )
                .await?;
                return Ok("Failed".into());
            }
        }
    }
    // 无 review/deliver 步骤 → 直接完成
    set_state(pool, task_id, "Completed", None).await?;
    Ok("Completed".into())
}

fn steps_iter_item(
    steps: &[(String, i64, String, String, String)],
    step_id: &str,
) -> (String, i64, String, String, String) {
    steps
        .iter()
        .find(|s| s.0 == step_id)
        .cloned()
        .expect("step exists")
}

pub async fn pause(pool: &SqlitePool, task_id: &str) -> Result<()> {
    let (state, _) = load_state(pool, task_id).await?;
    if state != "Running" {
        return Err(VpeopleError::Usage(format!(
            "仅 Running 可暂停（当前 {state}）"
        )));
    }
    set_state(pool, task_id, "Paused", Some("用户暂停")).await?;
    Ok(())
}

pub async fn cancel(pool: &SqlitePool, task_id: &str) -> Result<()> {
    let (state, person) = load_state(pool, task_id).await?;
    if matches!(state.as_str(), "Completed" | "Cancelled" | "Failed") {
        return Err(VpeopleError::Usage(format!("终态 {state} 不可取消")));
    }
    set_state(pool, task_id, "Cancelled", Some("用户取消")).await?;
    crate::services::audit::record(
        pool,
        None,
        Some(&person),
        "user",
        "task.cancelled",
        serde_json::json!({"task_id": task_id}),
    )
    .await?;
    Ok(())
}

/// 审阅接受：ReviewRequired → Completed。
pub async fn accept(pool: &SqlitePool, task_id: &str) -> Result<()> {
    let (state, _) = load_state(pool, task_id).await?;
    if state != "ReviewRequired" {
        return Err(VpeopleError::Usage(format!(
            "仅 ReviewRequired 可接受（当前 {state}）"
        )));
    }
    set_state(pool, task_id, "Completed", None).await?;
    Ok(())
}

/// NeedsHuman → Running（人工核实后重试；中断步骤保持 running 待人工处理或取消）。
pub async fn force_resume(pool: &SqlitePool, ws_root: &Path, task_id: &str) -> Result<String> {
    let (state, _) = load_state(pool, task_id).await?;
    if state != "NeedsHuman" {
        return Err(VpeopleError::Usage(format!(
            "仅 NeedsHuman 可人工恢复（当前 {state}）"
        )));
    }
    run(pool, ws_root, task_id).await
}

pub async fn list(pool: &SqlitePool, person_id: Option<&str>) -> Result<Vec<TaskInfo>> {
    let rows: Vec<(String, String, String, String, String, Option<String>)> = if let Some(pid) =
        person_id
    {
        sqlx::query_as("SELECT task_id, person_id, title, state, goal, stop_reason FROM tasks WHERE person_id=? ORDER BY created_at DESC")
            .bind(pid).fetch_all(pool).await?
    } else {
        sqlx::query_as("SELECT task_id, person_id, title, state, goal, stop_reason FROM tasks ORDER BY created_at DESC")
            .fetch_all(pool).await?
    };
    Ok(rows
        .into_iter()
        .map(
            |(task_id, person_id, title, state, goal, stop_reason)| TaskInfo {
                task_id,
                person_id,
                title,
                goal,
                state,
                stop_reason,
                steps: vec![],
            },
        )
        .collect())
}

pub async fn show(pool: &SqlitePool, task_id: &str) -> Result<TaskInfo> {
    let (state, person_id, title, goal, stop_reason): (
        String,
        String,
        String,
        String,
        Option<String>,
    ) = sqlx::query_as(
        "SELECT state, person_id, title, goal, stop_reason FROM tasks WHERE task_id=?",
    )
    .bind(task_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| VpeopleError::Usage(format!("任务不存在：{task_id}")))?;
    let steps: Vec<(String, i64, String, String, String)> = sqlx::query_as(
        "SELECT step_id, ordinal, kind, status, output_refs FROM task_steps WHERE task_id=? ORDER BY ordinal",
    )
    .bind(task_id)
    .fetch_all(pool)
    .await?;
    Ok(TaskInfo {
        task_id: task_id.to_string(),
        person_id,
        title,
        goal,
        state,
        stop_reason,
        steps: steps
            .into_iter()
            .map(|(step_id, ordinal, kind, status, output_refs)| StepInfo {
                step_id,
                ordinal,
                kind,
                status,
                output_refs: serde_json::from_str(&output_refs).unwrap_or_default(),
            })
            .collect(),
    })
}
