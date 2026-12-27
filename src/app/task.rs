//! 任务用例（detailed-design §3.7/§3.9）：
//! Planned → Running →（review 门）ReviewRequired → Completed；
//! Failed / Cancelled 终态可入；NeedsHuman 经人工 resolve 回填后转 Paused 可继续。
//! 恢复规则（§4.5）：done 步骤绝不重复执行；running 态中断的步骤
//! 结果未知 → 转 NeedsHuman，不盲目重跑非幂等副作用；
//! 未执行的 tool 步骤不占位放行（转 NeedsHuman，交付被阻止，T01）；
//! 交付门校验证据引用（T04）；恢复场景 review 门不得跳过（T03）。

use std::path::Path;

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::error::{AipError, Result};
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
    pub person_revision: Option<String>,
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
    /// 执行时刻的输入版本快照（Person head commit / 产物哈希，第 4 轮）
    pub input_version: serde_json::Value,
    /// 步骤验证结果（checks 数组，第 4 轮）
    pub verify_result: Option<serde_json::Value>,
}

pub async fn create(
    pool: &SqlitePool,
    person_id: &str,
    title: &str,
    goal: &str,
    steps: &[StepSpec],
) -> Result<String> {
    create_with_budget(pool, person_id, title, goal, steps, serde_json::json!({})).await
}

/// 创建任务（可带预算：`{"max_steps": N}` = 单次 run 执行预算，缺省不限制）。
pub async fn create_with_budget(
    pool: &SqlitePool,
    person_id: &str,
    title: &str,
    goal: &str,
    steps: &[StepSpec],
    budget_json: serde_json::Value,
) -> Result<String> {
    if steps.is_empty() {
        return Err(AipError::Usage("任务至少需要一个步骤".into()));
    }
    if !budget_json.is_object() {
        return Err(AipError::Usage("budget_json 必须是 JSON 对象".into()));
    }
    if let Some(n) = budget_json.get("max_steps") {
        if n.as_u64().is_none() {
            return Err(AipError::Usage("budget.max_steps 必须是非负整数".into()));
        }
    }
    for s in steps {
        if !["tool", "draft", "review", "deliver"].contains(&s.kind.as_str()) {
            return Err(AipError::Usage(format!(
                "未知步骤类型 {}（支持 tool/draft/review/deliver）",
                s.kind
            )));
        }
    }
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
        if step.name.as_deref() == Some("aiv")
            && req["operation"] == "script.propose"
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
                || step.name.as_deref() != Some("aik")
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
    let task_id = ids::new_id();
    let now = ids::now_iso();
    sqlx::query(
        "INSERT INTO tasks (task_id, person_id, title, goal, auto_level, input_refs, budget_json, state, created_at, updated_at, person_revision) \
         VALUES (?, ?, ?, ?, 'A2', '{}', ?, 'Planned', ?, ?, (SELECT b.head_commit_id FROM branches b JOIN people p ON p.person_id=b.person_id AND p.current_branch=b.name WHERE p.person_id=?))",
    )
    .bind(&task_id)
    .bind(person_id)
    .bind(title)
    .bind(goal)
    .bind(budget_json.to_string())
    .bind(&now)
    .bind(&now)
    .bind(person_id)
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
    r.ok_or_else(|| AipError::Usage(format!("任务不存在：{task_id}")))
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

    if kind == "tool" {
        if let Some(capability_id) = spec.name.as_deref() {
            return run_capability_step(
                pool,
                ws_root,
                task_id,
                step_id,
                idem,
                capability_id,
                &spec,
            )
            .await;
        }
        // 兼容旧式人工工具步骤；run() 会将其停在 NeedsHuman 门。
        return Err(AipError::Usage(
            "工具步骤待人工执行，不应进入能力调度".into(),
        ));
    }
    // review/deliver 在 run() 的门里处理。
    if kind != "draft" {
        return Err(AipError::Usage(format!("步骤类型 {kind} 不可作为执行步骤")));
    }
    let name = spec
        .name
        .clone()
        .unwrap_or_else(|| format!("step{ordinal}"));
    let content = spec.content.clone().unwrap_or_default();
    let o = crate::app::document::draft_create(pool, ws_root, &person.0, &name, &content).await?;
    // 步骤执行记录（第 4 轮）：输入版本 = Person head + 产物哈希/revision；
    // 验证结果 = 产物行存在 + 哈希已入对象库（draft_create 内已校验写入）
    let (branch,): (String,) =
        sqlx::query_as("SELECT current_branch FROM people WHERE person_id=?")
            .bind(&person.0)
            .fetch_one(pool)
            .await?;
    let head = crate::core::timeline::head(pool, &person.0, &branch).await?;
    let doc_exists: Option<(String,)> =
        sqlx::query_as("SELECT document_id FROM documents WHERE document_id=? AND person_id=?")
            .bind(&o.document_id)
            .bind(&person.0)
            .fetch_optional(pool)
            .await?;
    let input_version = serde_json::json!({
        "person_commit": head,
        "content_hash": o.original_hash,
        "revision": o.revision,
    });
    let verify_result = serde_json::json!({
        "checks": [
            {"check": "document_exists", "ok": doc_exists.is_some()},
            {"check": "content_hash_recorded", "ok": !o.original_hash.is_empty()},
        ],
        "document_id": o.document_id,
    });
    sqlx::query(
        "UPDATE task_steps SET status='done', output_refs=?, input_version=?, verify_result=? WHERE task_id=? AND step_id=?",
    )
    .bind(serde_json::json!({"document_id": o.document_id}).to_string())
    .bind(input_version.to_string())
    .bind(verify_result.to_string())
    .bind(task_id)
    .bind(step_id)
    .execute(pool)
    .await?;
    let _ = idem;
    Ok(serde_json::json!({"document_id": o.document_id}))
}

async fn run_capability_step(
    pool: &SqlitePool,
    ws_root: &Path,
    task_id: &str,
    step_id: &str,
    idempotency_key: &str,
    capability_id: &str,
    spec: &StepSpec,
) -> Result<serde_json::Value> {
    let content = spec
        .content
        .as_deref()
        .ok_or_else(|| AipError::Usage("能力工具步骤缺少 content JSON 请求".into()))?;
    let mut request: serde_json::Value = serde_json::from_str(content)?;
    let object = request
        .as_object_mut()
        .ok_or_else(|| AipError::Usage("能力工具请求必须是 JSON 对象".into()))?;
    // 合集队列只用于本地进度管理。
    object.remove("document_queue");
    let operation = object
        .get("operation")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| AipError::Usage("能力工具请求缺少 operation".into()))?
        .to_string();
    let (person_id, person_revision): (String, Option<String>) =
        sqlx::query_as("SELECT person_id,person_revision FROM tasks WHERE task_id=?")
            .bind(task_id)
            .fetch_one(pool)
            .await?;
    let supplied_person = object
        .get("person")
        .and_then(|p| p.get("id"))
        .and_then(serde_json::Value::as_str);
    if supplied_person.is_some_and(|id| id != person_id) {
        return Err(AipError::PolicyDenied(
            "能力请求 Person 与任务归属不匹配".into(),
        ));
    }
    object
        .entry("protocol")
        .or_insert(serde_json::json!(crate::app::capability::PROTOCOL_VERSION));
    object.insert("capability".into(), serde_json::json!(capability_id));
    object.insert("task_id".into(), serde_json::json!(task_id));
    if object
        .get("person")
        .and_then(|v| v.get("revision"))
        .is_some_and(|v| v != &serde_json::json!(person_revision))
    {
        return Err(AipError::PolicyDenied("请求与任务人物版本不符".into()));
    }
    let mut identity = serde_json::json!({"id":person_id});
    if let Some(rev) = &person_revision {
        identity["revision"] = rev.clone().into();
    }
    object.insert("person".into(), identity);
    if !object.contains_key("output_dir") {
        return Err(AipError::Usage("能力工具请求缺少 output_dir".into()));
    }

    let timeout_secs = match object.get("timeout_secs") {
        None => 120,
        Some(value) => value
            .as_u64()
            .filter(|n| (1..=120).contains(n))
            .ok_or_else(|| AipError::Usage("timeout_secs 必须是 1 到 120 的整数".into()))?,
    };
    let root: Option<(String,)> =
        sqlx::query_as("SELECT root_path FROM capability_installations WHERE capability_id=?")
            .bind(capability_id)
            .fetch_optional(pool)
            .await?;
    let Some((capability_root,)) = root else {
        return Err(AipError::ConfigMissing(format!(
            "能力未安装：{capability_id}"
        )));
    };
    let capability = crate::app::capability::load(Path::new(&capability_root))?;
    crate::app::capability::ensure_authorized(pool, &capability).await?;
    let (step_person,): (String,) = sqlx::query_as("SELECT person_id FROM tasks WHERE task_id=?")
        .bind(task_id)
        .fetch_one(pool)
        .await?;
    crate::app::capability::ensure_person_loaded(pool, &step_person, capability_id).await?;
    // 发布类操作没有确认摘要不得执行（framework.md §5：缺少明确授权时停止）。
    let mut account_env: Option<(String, String)> = None;
    if let Some(spec) = crate::app::operations::find(capability_id, &operation) {
        let options = object.get("options").cloned().unwrap_or_default();
        if let Some(message) = crate::app::operations::confirmation_error(spec, &options) {
            return Err(AipError::Usage(message));
        }
        if spec.account {
            let account = options["account"].as_str().unwrap_or_default();
            let platform = options["platform"].as_str().unwrap_or_default();
            let credentials = crate::app::accounts::credentials(ws_root, platform, account)?;
            account_env = Some(crate::app::accounts::env_for(
                platform,
                account,
                &credentials,
            ));
        }
    }
    let task_dir = step_dir(ws_root, task_id, step_id)?;
    std::fs::create_dir_all(&task_dir)?;
    if capability_id == "aiv" && matches!(operation.as_str(), "storyboard.plan" | "video.render") {
        let parent = object
            .get("script_task_id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| AipError::Usage("缺少 script_task_id".into()))?;
        let parent_revision: Option<String> =
            sqlx::query_scalar("SELECT person_revision FROM tasks WHERE task_id=? AND person_id=?")
                .bind(parent)
                .bind(&person_id)
                .fetch_optional(pool)
                .await?
                .ok_or_else(|| AipError::PolicyDenied("找不到当前人物的口播任务".into()))?;
        if parent_revision != person_revision {
            return Err(AipError::Conflict("口播和视频任务的人物版本不一致".into()));
        }
        let recording =
            super::recording::recording(pool, ws_root, &person_id, parent, None, None).await?;
        let script = super::script_review::review(pool, ws_root, parent, None, None).await?;
        if script["status"] != "accepted" || script["sha256"] != recording["script_sha256"] {
            return Err(AipError::Conflict("口播与录音版本不匹配".into()));
        }
        object.remove("identity");
        if let Some(profile) = super::identity::stage(
            pool,
            ws_root,
            &person_id,
            person_revision.as_deref(),
            &task_dir,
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
                let mut tmp = tempfile::NamedTempFile::new_in(&task_dir)?;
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
    let invocation_id = ids::new_id();
    let request_id = ids::new_id();
    object.insert("request_id".into(), serde_json::json!(request_id));
    let request_json = serde_json::to_string(&request)?;
    let request_hash = ids::sha256_hex(request_json.as_bytes());
    let now = ids::now_iso();
    sqlx::query(
        "INSERT INTO capability_invocations (invocation_id, task_id, step_id, capability_id, operation, idempotency_key, request_id, request_sha256, state, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, 'running', ?, ?)",
    )
    .bind(&invocation_id)
    .bind(task_id)
    .bind(step_id)
    .bind(capability_id)
    .bind(&operation)
    .bind(idempotency_key)
    .bind(&request_id)
    .bind(&request_hash)
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await?;

    let response = match crate::app::capability::invoke(
        &capability,
        &operation,
        &task_dir,
        request,
        timeout_secs,
        account_env.as_ref().map(|(n, v)| (n.as_str(), v.as_str())),
    )
    .await
    {
        Ok(response) => response,
        Err(error) => {
            let state = if error.code() == "E_BUSY" {
                "needs_human"
            } else {
                "failed"
            };
            sqlx::query(
                "UPDATE capability_invocations SET state=?, updated_at=? WHERE invocation_id=?",
            )
            .bind(state)
            .bind(ids::now_iso())
            .bind(&invocation_id)
            .execute(pool)
            .await?;
            return Err(error);
        }
    };
    if !response.ok {
        let message = response
            .error
            .as_ref()
            .map(|e| format!("能力调用失败 [{}]：{}", e.code, e.message))
            .unwrap_or_else(|| "能力调用失败".into());
        sqlx::query("UPDATE capability_invocations SET state='failed', response_json=?, updated_at=? WHERE invocation_id=?")
            .bind(serde_json::to_string(&response)?)
            .bind(ids::now_iso())
            .bind(&invocation_id)
            .execute(pool)
            .await?;
        return Err(AipError::Usage(message));
    }
    let response_json = serde_json::to_string(&response)?;
    sqlx::query("UPDATE capability_invocations SET state='completed', response_json=?, updated_at=? WHERE invocation_id=?")
        .bind(&response_json)
        .bind(ids::now_iso())
        .bind(&invocation_id)
        .execute(pool)
        .await?;
    let refs = serde_json::json!({
        "capability": capability_id,
        "operation": operation,
        "request_id": response.request_id,
        "artifacts": response.artifacts,
    });
    let input_version = serde_json::json!({"person_id": person_id, "person_revision":person_revision,
        "capability_id": capability_id, "capability_version": capability.manifest.version,
        "manifest_sha256": crate::app::capability::manifest_sha256(&capability)?,
        "request_sha256": request_hash});
    let verify = serde_json::json!({"checks":[{"check":"response_request_id","ok":true},{"check":"artifact_paths_and_hashes","ok":true}]});
    sqlx::query("UPDATE task_steps SET status='done', output_refs=?, input_version=?, verify_result=? WHERE task_id=? AND step_id=?")
        .bind(refs.to_string())
        .bind(input_version.to_string())
        .bind(verify.to_string())
        .bind(task_id)
        .bind(step_id)
        .execute(pool)
        .await?;
    crate::services::audit::record(
        pool,
        None,
        Some(&person_id),
        "system:capability",
        "capability.invoked",
        serde_json::json!({"task_id": task_id, "step_id": step_id, "capability": capability_id, "operation": operation, "request_id": response.request_id}),
    )
    .await?;
    Ok(refs)
}

async fn recover_completed_capability_step(
    pool: &SqlitePool,
    task_id: &str,
    step_id: &str,
) -> Result<bool> {
    let response: Option<(String,)> = sqlx::query_as(
        "SELECT response_json FROM capability_invocations WHERE task_id=? AND step_id=? AND state='completed'",
    )
    .bind(task_id)
    .bind(step_id)
    .fetch_optional(pool)
    .await?;
    let Some((response_json,)) = response else {
        return Ok(false);
    };
    let response: crate::app::capability::CapabilityResponse =
        serde_json::from_str(&response_json)?;
    let (capability_id, operation, request_hash): (String, String, String) = sqlx::query_as(
        "SELECT capability_id, operation, request_sha256 FROM capability_invocations WHERE task_id=? AND step_id=?",
    )
    .bind(task_id)
    .bind(step_id)
    .fetch_one(pool)
    .await?;
    let refs = serde_json::json!({
        "capability": capability_id,
        "operation": operation,
        "request_id": response.request_id,
        "artifacts": response.artifacts,
    });
    sqlx::query("UPDATE task_steps SET status='done', output_refs=?, verify_result=? WHERE task_id=? AND step_id=?")
        .bind(refs.to_string())
        .bind(serde_json::json!({"checks":[{"check":"durable_capability_receipt","ok":true}],"request_sha256":request_hash}).to_string())
        .bind(task_id)
        .bind(step_id)
        .execute(pool)
        .await?;
    Ok(true)
}

/// 已登记产物的绝对路径：只接受能力响应里声明的相对路径，且必须位于该步骤目录内。
pub fn artifact_path(root: &Path, task: &str, step: &str, rel: &str) -> Result<std::path::PathBuf> {
    let dir = step_dir(root, task, step)?;
    if !super::capability::safe_relative(rel) {
        return Err(AipError::Usage("产物路径无效".into()));
    }
    let file = dir.join(rel).canonicalize()?;
    if !file.starts_with(&dir) || !file.is_file() {
        return Err(AipError::Usage("产物不存在或越出步骤目录".into()));
    }
    Ok(file)
}

pub(super) fn step_dir(root: &Path, task: &str, step: &str) -> Result<std::path::PathBuf> {
    let mut dir = root.canonicalize()?;
    for part in ["staging", "tasks", task, step] {
        if !super::capability::safe_relative(part) || Path::new(part).components().count() != 1 {
            return Err(AipError::Usage("任务路径无效".into()));
        }
        dir.push(part);
        if dir.is_symlink() {
            return Err(AipError::PolicyDenied("任务目录不能是符号链接".into()));
        }
    }
    Ok(dir)
}

/// 只复制用户显式指定且与计划摘要一致的文件。
pub async fn stage(
    pool: &SqlitePool,
    root: &Path,
    task: &str,
    step: &str,
    name: &str,
    source: &Path,
) -> Result<String> {
    use std::io::Write;
    if !super::capability::safe_relative(name) || !name.starts_with("in/") || !source.is_file() {
        return Err(AipError::Usage("需提供普通文件和 in/ 下的相对路径".into()));
    }
    let raw:String=sqlx::query_scalar("SELECT s.input_refs FROM task_steps s JOIN tasks t ON t.task_id=s.task_id WHERE s.task_id=? AND s.step_id=? AND s.kind='tool' AND s.status='pending' AND t.state IN ('Planned','Paused')")
        .bind(task).bind(step).fetch_optional(pool).await?.ok_or_else(||AipError::Usage("仅待执行的工具步骤可暂存输入".into()))?;
    let spec: StepSpec = serde_json::from_str(&raw)?;
    let request: serde_json::Value = serde_json::from_str(spec.content.as_deref().unwrap_or(""))?;
    let inputs = request["inputs"]
        .as_array()
        .ok_or_else(|| AipError::Usage("缺少 inputs".into()))?;
    let mut matches = inputs.iter().filter(|v| v["path"] == name);
    let expected = matches
        .next()
        .and_then(|v| v["sha256"].as_str())
        .ok_or_else(|| AipError::Usage("未声明输入或摘要".into()))?;
    let bytes = std::fs::read(source)?;
    let digest = ids::sha256_hex(&bytes);
    if matches.next().is_some() || !digest.eq_ignore_ascii_case(expected) {
        return Err(AipError::Conflict("输入重复或摘要不符".into()));
    }
    let mut dir = step_dir(root, task, step)?;
    for component in Path::new(name).parent().unwrap().components() {
        dir.push(component);
        if dir.is_symlink() {
            return Err(AipError::PolicyDenied("输入目录不能是符号链接".into()));
        }
    }
    std::fs::create_dir_all(&dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(&dir)?;
    tmp.write_all(&bytes)?;
    tmp.persist_noclobber(dir.join(Path::new(name).file_name().unwrap()))
        .map_err(|e| e.error)?;
    Ok(digest)
}

/// 交付前证据校验（iteration.md T04）：done 步骤 output_refs 引用的
/// document_id 必须存在且属于本 Person；无效引用报 E_DOCUMENT_MISSING 并指明步骤。
async fn verify_outputs(pool: &SqlitePool, person_id: &str, task_id: &str) -> Result<()> {
    let receipts:Vec<(String,String)>=sqlx::query_as("SELECT step_id,response_json FROM capability_invocations WHERE task_id=? AND state='completed'")
        .bind(task_id).fetch_all(pool).await?;
    for (step, raw) in receipts {
        let options = pool.connect_options();
        let root = options
            .get_filename()
            .parent()
            .ok_or_else(|| AipError::Usage("无法定位工作区".into()))?;
        let dir = step_dir(root, task_id, &step)?;
        let response: super::capability::CapabilityResponse = serde_json::from_str(&raw)?;
        for artifact in response.artifacts {
            super::capability::validate_artifact(&dir, &dir, &artifact).map_err(|_| {
                AipError::Conflict(format!("步骤 {step} 产物已改变或缺失，请重新生成并审核"))
            })?;
        }
    }
    let rows: Vec<(i64, String, String)> = sqlx::query_as(
        "SELECT ordinal, kind, output_refs FROM task_steps \
         WHERE task_id=? AND status='done' ORDER BY ordinal",
    )
    .bind(task_id)
    .fetch_all(pool)
    .await?;
    for (ordinal, kind, refs) in rows {
        let v: serde_json::Value = serde_json::from_str(&refs).unwrap_or_default();
        if let Some(doc_id) = v.get("document_id").and_then(|x| x.as_str()) {
            let hit: Option<(String,)> = sqlx::query_as(
                "SELECT document_id FROM documents WHERE document_id=? AND person_id=?",
            )
            .bind(doc_id)
            .bind(person_id)
            .fetch_optional(pool)
            .await?;
            if hit.is_none() {
                return Err(AipError::DocumentMissing(format!(
                    "交付证据引用无效：步骤 #{ordinal}（{kind}）引用的文档 {doc_id} 不存在或不属于本 Person"
                )));
            }
        }
    }
    Ok(())
}

/// 运行任务到 review 门/完成/失败。返回到达的状态。
/// 步数预算（第 4 轮）：`budget_json.max_steps` 是**单次 run** 的执行预算
/// （落稿步骤计数；review/deliver 门不消耗），达到上限转 Paused，
/// resume 继续时预算重新计；缺省 `{}` 不限制（向后兼容）。
pub async fn run(pool: &SqlitePool, ws_root: &Path, task_id: &str) -> Result<String> {
    let (state, person_id) = load_state(pool, task_id).await?;
    if !matches!(state.as_str(), "Planned" | "Paused" | "Running") {
        return Err(AipError::Usage(format!("任务状态 {state} 不可运行")));
    }
    set_state(pool, task_id, "Running", None).await?;
    let (budget_json,): (String,) = sqlx::query_as("SELECT budget_json FROM tasks WHERE task_id=?")
        .bind(task_id)
        .fetch_one(pool)
        .await?;
    let budget: serde_json::Value = serde_json::from_str(&budget_json).unwrap_or_default();
    let max_steps = budget.get("max_steps").and_then(|v| v.as_u64());
    let mut executed: u64 = 0;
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
                if kind == "tool"
                    && recover_completed_capability_step(pool, task_id, step_id).await?
                {
                    continue;
                }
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
        if kind == "tool" {
            let spec: StepSpec = serde_json::from_str(_input)?;
            let has_request = spec
                .content
                .as_deref()
                .and_then(|text| serde_json::from_str::<serde_json::Value>(text).ok())
                .is_some_and(|value| value.get("operation").is_some());
            if spec.name.is_none() || !has_request {
                // 兼容旧人工工具步骤；名称和请求齐全才走 protocol v1。
                let reason = format!(
                    "工具步骤 {step_id} 待人工执行：在对话中完成工具调用后，\
                     用 aip task resolve {task_id} {step_id} --confirm --output <json> 回填结果，\
                     或 --reset 重试"
                );
                set_state(pool, task_id, "NeedsHuman", Some(&reason)).await?;
                crate::services::audit::record(
                    pool,
                    None,
                    Some(&person_id),
                    "system:task",
                    "task.needs_human",
                    serde_json::json!({"task_id": task_id, "step_id": step_id, "cause": "tool_awaiting"}),
                )
                .await?;
                return Ok("NeedsHuman".into());
            }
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
            // 交付门（T04）：证据引用先校验，无效引用不放行交付
            if let Err(e) = verify_outputs(pool, &person_id, task_id).await {
                let reason = format!(
                    "{e}；用 aip task resolve {task_id} <step-id> --confirm --output <json> 修正引用后 resume"
                );
                set_state(pool, task_id, "NeedsHuman", Some(&reason)).await?;
                crate::services::audit::record(
                    pool,
                    None,
                    Some(&person_id),
                    "system:task",
                    "task.needs_human",
                    serde_json::json!({"task_id": task_id, "step_id": step_id, "cause": "invalid_evidence"}),
                )
                .await?;
                return Ok("NeedsHuman".into());
            }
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
            // 交付点消费一次性要求（第 5 轮）
            crate::services::memory::consume_one_off(pool, &person_id).await?;
            return Ok("Completed".into());
        }
        // 预算门（第 4 轮）：本轮执行额度用完 → 暂停（不是失败），可恢复
        if let Some(max) = max_steps {
            if executed >= max {
                let reason = format!(
                    "本轮步数预算耗尽（max_steps={max}）；aip task resume 继续（预算重新计）"
                );
                set_state(pool, task_id, "Paused", Some(&reason)).await?;
                crate::services::audit::record(
                    pool,
                    None,
                    Some(&person_id),
                    "system:task",
                    "task.budget_paused",
                    serde_json::json!({"task_id": task_id, "executed": executed, "max_steps": max}),
                )
                .await?;
                return Ok("Paused".into());
            }
        }
        match run_step(pool, ws_root, task_id, &steps_iter_item(&steps, step_id)).await {
            Ok(_) => {
                executed += 1;
            }
            Err(e) => {
                if kind == "tool" && e.code() == "E_BUSY" {
                    let reason = format!("能力步骤 {step_id} 执行超时，副作用结果未知；请核实后 resolve，不要直接重放");
                    set_state(pool, task_id, "NeedsHuman", Some(&reason)).await?;
                    crate::services::audit::record(
                        pool,
                        None,
                        Some(&person_id),
                        "system:task",
                        "task.needs_human",
                        serde_json::json!({"task_id": task_id, "step_id": step_id, "cause": "capability_outcome_unknown"}),
                    ).await?;
                    return Ok("NeedsHuman".into());
                }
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
    // 步骤跑完（含恢复场景全部 done）：有 review 步骤 → review 门不得跳过（T03）；
    // 否则交付前校验证据引用后完成。
    let (review_count,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM task_steps WHERE task_id=? AND kind='review'")
            .bind(task_id)
            .fetch_one(pool)
            .await?;
    if review_count > 0 {
        set_state(pool, task_id, "ReviewRequired", Some("等待用户审阅产物")).await?;
        return Ok("ReviewRequired".into());
    }
    if let Err(e) = verify_outputs(pool, &person_id, task_id).await {
        let reason = format!(
            "{e}；用 aip task resolve {task_id} <step-id> --confirm --output <json> 修正引用后 resume"
        );
        set_state(pool, task_id, "NeedsHuman", Some(&reason)).await?;
        crate::services::audit::record(
            pool,
            None,
            Some(&person_id),
            "system:task",
            "task.needs_human",
            serde_json::json!({"task_id": task_id, "cause": "invalid_evidence"}),
        )
        .await?;
        return Ok("NeedsHuman".into());
    }
    set_state(pool, task_id, "Completed", None).await?;
    // 兜底完成同样是交付点：消费一次性要求（第 5 轮）
    crate::services::memory::consume_one_off(pool, &person_id).await?;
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
        return Err(AipError::Usage(format!(
            "仅 Running 可暂停（当前 {state}）"
        )));
    }
    set_state(pool, task_id, "Paused", Some("用户暂停")).await?;
    Ok(())
}

pub async fn cancel(pool: &SqlitePool, task_id: &str) -> Result<()> {
    let (state, person) = load_state(pool, task_id).await?;
    if matches!(state.as_str(), "Completed" | "Cancelled" | "Failed") {
        return Err(AipError::Usage(format!("终态 {state} 不可取消")));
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

/// 审阅接受：ReviewRequired → Completed。交付前校验证据引用（T04）。
pub async fn accept(pool: &SqlitePool, task_id: &str) -> Result<()> {
    accept_checked(pool, task_id, None).await
}
pub async fn accept_checked(
    pool: &SqlitePool,
    task_id: &str,
    script_hash: Option<&str>,
) -> Result<()> {
    let (state, person_id) = load_state(pool, task_id).await?;
    if state != "ReviewRequired" {
        return Err(AipError::Usage(format!(
            "仅 ReviewRequired 可接受（当前 {state}）"
        )));
    }
    verify_outputs(pool, &person_id, task_id).await?;
    let mut tx = pool.begin().await?;
    let updated=sqlx::query("UPDATE tasks SET state='Completed',stop_reason=NULL,updated_at=? WHERE task_id=? AND state='ReviewRequired'")
        .bind(ids::now_iso()).bind(task_id).execute(&mut *tx).await?;
    if updated.rows_affected() != 1 {
        return Err(AipError::Conflict("任务状态已变化".into()));
    }
    let options = pool.connect_options();
    let root = options
        .get_filename()
        .parent()
        .ok_or_else(|| AipError::Usage("无法定位工作区".into()))?;
    if super::script_review::ensure_snapshot(&mut tx, root, task_id).await? {
        super::script_review::accept(&mut tx, task_id, script_hash).await?;
    } else if script_hash.is_some() {
        return Err(AipError::Usage("非口播任务".into()));
    }
    let first: Option<(String, String)> = sqlx::query_as(
        "SELECT step_id,input_refs FROM task_steps WHERE task_id=? AND ordinal=0 AND kind='tool'",
    )
    .bind(task_id)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some((step, raw)) = first {
        let spec: StepSpec = serde_json::from_str(&raw)?;
        let req: serde_json::Value =
            serde_json::from_str(spec.content.as_deref().unwrap_or("")).unwrap_or_default();
        if let Some(rows) = req.get("document_queue") {
            let receipt:String=sqlx::query_scalar("SELECT response_json FROM capability_invocations WHERE task_id=? AND step_id=? AND state='completed' AND capability_id='aik' AND operation='document.propose'")
                .bind(task_id).bind(&step).fetch_optional(&mut *tx).await?.ok_or_else(||AipError::Conflict("缺少草稿完成回执".into()))?;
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
                    &mut tx,
                    &person_id,
                    task_id,
                    req["item_id"].as_str().unwrap_or_default(),
                    &bytes,
                )
                .await?;
            sqlx::query("UPDATE task_steps SET status='done' WHERE task_id=? AND kind='deliver'")
                .bind(task_id)
                .execute(&mut *tx)
                .await?;
        }
    }
    tx.commit().await?;
    // 审阅接受也是交付点：消费一次性要求（第 5 轮）
    crate::services::memory::consume_one_off(pool, &person_id).await?;
    Ok(())
}

/// 人工回填步骤结果（iteration.md T01/T02：区分待人工处理、实际执行、结果未知）。
///
/// - NeedsHuman + 步骤 `pending`/`running` + confirm：人工核实工具已实际执行，
///   回填真实 output_refs → 步骤 `done`，任务转 Paused（`aip task resume` 继续）。
/// - NeedsHuman + 步骤 `pending`/`running` + reset：人工核实副作用未落地，
///   允许重试 → 步骤回 `pending`，任务转 Paused。
/// - done 步骤 + confirm：修正交付证据引用（T04 修复路径），任务转 Paused
///   （ReviewRequired 场景保持 ReviewRequired，修正后重新 accept）。
/// - 确认必须附 output_refs——没有证据不放行。
pub async fn resolve_step(
    pool: &SqlitePool,
    task_id: &str,
    step_id: &str,
    confirmed: bool,
    output_refs: Option<serde_json::Value>,
) -> Result<String> {
    let (state, person_id) = load_state(pool, task_id).await?;
    if !matches!(state.as_str(), "NeedsHuman" | "ReviewRequired") {
        return Err(AipError::Usage(format!(
            "仅 NeedsHuman/ReviewRequired 可回填步骤结果（当前 {state}）"
        )));
    }
    let (status, kind): (String, String) =
        sqlx::query_as("SELECT status, kind FROM task_steps WHERE task_id=? AND step_id=?")
            .bind(task_id)
            .bind(step_id)
            .fetch_optional(pool)
            .await?
            .ok_or_else(|| AipError::Usage(format!("步骤不存在：{step_id}")))?;

    if confirmed {
        let refs = output_refs.ok_or_else(|| {
            AipError::Usage("确认步骤结果必须附 output_refs（无证据不放行）".into())
        })?;
        // 回填也是一次「执行」：记录输入版本（裁决者）与验证结果（第 4 轮）
        let input_version = serde_json::json!({"resolved_by": "user", "at": ids::now_iso()});
        let verify_result =
            serde_json::json!({"checks": [{"check": "output_refs_present", "ok": true}]});
        sqlx::query(
            "UPDATE task_steps SET status='done', output_refs=?, input_version=?, verify_result=? WHERE task_id=? AND step_id=?",
        )
        .bind(refs.to_string())
        .bind(input_version.to_string())
        .bind(verify_result.to_string())
        .bind(task_id)
        .bind(step_id)
        .execute(pool)
        .await?;
        sqlx::query("UPDATE capability_invocations SET state='confirmed', response_json=?, updated_at=? WHERE task_id=? AND step_id=? AND state IN ('running','needs_human','completed')")
            .bind(refs.to_string())
            .bind(ids::now_iso())
            .bind(task_id)
            .bind(step_id)
            .execute(pool)
            .await?;
        let fixing_done = status == "done";
        let event = if fixing_done {
            "task.step_evidence_fixed"
        } else {
            "task.step_resolved"
        };
        crate::services::audit::record(
            pool,
            None,
            Some(&person_id),
            "user",
            event,
            serde_json::json!({"task_id": task_id, "step_id": step_id, "kind": kind, "output_refs": refs}),
        )
        .await?;
        if state == "ReviewRequired" {
            return Ok("ReviewRequired".into());
        }
        set_state(pool, task_id, "Paused", Some("人工已核实步骤结果，可继续")).await?;
        return Ok("Paused".into());
    }

    let receipt: Option<(String,)> =
        sqlx::query_as("SELECT state FROM capability_invocations WHERE task_id=? AND step_id=?")
            .bind(task_id)
            .bind(step_id)
            .fetch_optional(pool)
            .await?;
    if receipt
        .as_ref()
        .is_some_and(|(state,)| state == "completed")
    {
        return Err(AipError::Usage(
            "能力已有完成回执，不能 reset 重放；请用 --confirm --output 确认现有结果".into(),
        ));
    }
    // reset：仅未完成步骤可重置（done 步骤用 confirm 修正引用）
    if status == "done" {
        return Err(AipError::Usage(
            "done 步骤不可 reset；用 --confirm --output 修正引用".into(),
        ));
    }
    if !matches!(status.as_str(), "pending" | "running") {
        return Err(AipError::Usage(format!("步骤状态 {status} 不可 reset")));
    }
    sqlx::query(
        "UPDATE task_steps SET status='pending', output_refs='{}' WHERE task_id=? AND step_id=?",
    )
    .bind(task_id)
    .bind(step_id)
    .execute(pool)
    .await?;
    sqlx::query("DELETE FROM capability_invocations WHERE task_id=? AND step_id=? AND state IN ('running','needs_human','failed')")
        .bind(task_id)
        .bind(step_id)
        .execute(pool)
        .await?;
    crate::services::audit::record(
        pool,
        None,
        Some(&person_id),
        "user",
        "task.step_resolved",
        serde_json::json!({"task_id": task_id, "step_id": step_id, "kind": kind, "decision": "reset"}),
    )
    .await?;
    set_state(
        pool,
        task_id,
        "Paused",
        Some("人工核实副作用未落地，允许重试"),
    )
    .await?;
    Ok("Paused".into())
}

pub async fn list(pool: &SqlitePool, person_id: Option<&str>) -> Result<Vec<TaskInfo>> {
    let rows: Vec<(
        String,
        String,
        String,
        String,
        String,
        Option<String>,
        Option<String>,
    )> = if let Some(pid) = person_id {
        sqlx::query_as("SELECT task_id, person_id, title, state, goal, stop_reason,person_revision FROM tasks WHERE person_id=? ORDER BY created_at DESC")
            .bind(pid).fetch_all(pool).await?
    } else {
        sqlx::query_as("SELECT task_id, person_id, title, state, goal, stop_reason,person_revision FROM tasks ORDER BY created_at DESC")
            .fetch_all(pool).await?
    };
    Ok(rows
        .into_iter()
        .map(
            |(task_id, person_id, title, state, goal, stop_reason, person_revision)| TaskInfo {
                task_id,
                person_id,
                title,
                goal,
                state,
                stop_reason,
                person_revision,
                steps: vec![],
            },
        )
        .collect())
}

pub async fn show(pool: &SqlitePool, task_id: &str) -> Result<TaskInfo> {
    let (state, person_id, title, goal, stop_reason,person_revision): (
        String,
        String,
        String,
        String,
        Option<String>,Option<String>,
    ) = sqlx::query_as(
        "SELECT state, person_id, title, goal, stop_reason,person_revision FROM tasks WHERE task_id=?",
    )
    .bind(task_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AipError::Usage(format!("任务不存在：{task_id}")))?;
    let steps: Vec<(String, i64, String, String, String, String, Option<String>)> =
        sqlx::query_as(
            "SELECT step_id, ordinal, kind, status, output_refs, input_version, verify_result FROM task_steps WHERE task_id=? ORDER BY ordinal",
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
        person_revision,
        steps: steps
            .into_iter()
            .map(
                |(step_id, ordinal, kind, status, output_refs, input_version, verify_result)| {
                    StepInfo {
                        step_id,
                        ordinal,
                        kind,
                        status,
                        output_refs: serde_json::from_str(&output_refs).unwrap_or_default(),
                        input_version: serde_json::from_str(&input_version).unwrap_or_default(),
                        verify_result: verify_result
                            .as_deref()
                            .and_then(|s| serde_json::from_str(s).ok()),
                    }
                },
            )
            .collect(),
    })
}
