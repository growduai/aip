//! 从已审核交付物创建发布预检或草稿任务。
//! 平台与能力由清单声明决定，宿主不内置平台名；草稿提交有外部影响但不会群发。
use std::path::Path;

use serde_json::json;

use crate::error::{AipError, Result};

pub struct CheckRequest<'a> {
    pub source_task: &'a str,
    pub source_step: &'a str,
    pub artifact_index: usize,
    pub platform: &'a str,
    pub account: &'a str,
    pub visibility: &'a str,
    pub title: Option<&'a str>,
}

fn text<'a>(value: &'a str, max: usize, what: &str) -> Result<&'a str> {
    let v = value.trim();
    if v.is_empty() || v.chars().count() > max || v.contains('\0') {
        return Err(AipError::Usage(format!("{what}不能为空且不超过 {max} 字")));
    }
    Ok(v)
}

/// 返回 (检查任务 ID, 运行后状态, 发布意图 ID)。来源任务必须已完成审核，交付物按登记摘要复核。
pub async fn create_check_task(
    pool: &sqlx::SqlitePool,
    root: &Path,
    person: &str,
    req: CheckRequest<'_>,
) -> Result<(String, String, String)> {
    let p = crate::app::person::resolve(pool, person).await?;
    let source = crate::app::task::show(pool, req.source_task).await?;
    if source.person_id != p.person_id {
        return Err(AipError::Usage("交付物不属于当前人物".into()));
    }
    if source.state != "Completed" {
        return Err(AipError::Usage(format!(
            "只有审核通过（Completed）的交付物才能进入分发检查，当前 {}",
            source.state
        )));
    }
    let step = source
        .steps
        .iter()
        .find(|s| s.step_id == req.source_step)
        .ok_or_else(|| AipError::Usage("来源步骤不存在".into()))?;
    let artifact = step.output_refs["artifacts"]
        .as_array()
        .and_then(|a| a.get(req.artifact_index))
        .ok_or_else(|| AipError::Usage("来源产物不存在".into()))?;
    let kind = artifact["kind"].as_str().unwrap_or_default();
    if !matches!(kind, "article_bundle" | "video") {
        return Err(AipError::Usage(format!(
            "产物类型 {kind} 不能分发，需要 article_bundle 或 video"
        )));
    }
    let rel = artifact["path"].as_str().unwrap_or_default();
    let sha = artifact["sha256"].as_str().unwrap_or_default();
    let file = crate::app::task::artifact_path(root, req.source_task, req.source_step, rel)?;
    if crate::ids::sha256_hex(&std::fs::read(&file)?) != sha.to_ascii_lowercase() {
        return Err(AipError::Conflict(
            "交付物已变化，请回到来源任务核对".into(),
        ));
    }
    let platform = text(req.platform, 40, "平台")?;
    let account = text(req.account, 120, "账号引用")?;
    if !matches!(req.visibility, "public" | "private" | "unlisted") {
        return Err(AipError::Usage(
            "可见范围只支持 public、private、unlisted".into(),
        ));
    }
    let name = format!(
        "in/{}",
        rel.rsplit('/')
            .next()
            .filter(|n| !n.is_empty())
            .unwrap_or("deliverable")
    );
    let (capability_id, _) =
        crate::app::capability::require_provider(pool, Some(&p.person_id), "publish.check").await?;
    let spec = crate::app::operations::spec(pool, &capability_id, "publish.check")
        .await?
        .ok_or_else(|| AipError::ConfigMissing("发布能力没有声明 publish.check 操作".into()))?;
    if let Some(message) = crate::app::operations::platform_error(&spec, platform) {
        return Err(AipError::PolicyDenied(message));
    }
    let mut options = json!({
        "platform": platform,
        "account": account,
        "visibility": req.visibility,
    });
    if let Some(t) = req.title.map(str::trim).filter(|t| !t.is_empty()) {
        options["title"] = json!(text(t, 200, "标题")?);
    }
    let intent_id = crate::app::intent::attach(&spec, &p.person_id, &[sha], &mut options)?;
    let request = json!({
        "protocol": 1,
        "capability": capability_id,
        "operation": "publish.check",
        "inputs": [{"kind": kind, "path": name, "sha256": sha}],
        "options": options,
        "output_dir": "out",
    });
    let steps = crate::app::operations::task_steps(&spec, &request, false);
    let task_id = crate::app::work_thread::scope(
        crate::app::work_thread::Origin::Task(req.source_task.to_string()),
        crate::app::task::create(
            pool,
            &p.person_id,
            &format!("分发检查 · {}", source.title),
            &format!("对 {platform} 的分发条件做只读检查，不提交不发布"),
            &steps,
        ),
    )
    .await?;
    let info = crate::app::task::show(pool, &task_id).await?;
    let step = info
        .steps
        .first()
        .map(|s| s.step_id.clone())
        .ok_or_else(|| AipError::Usage("任务缺少步骤".into()))?;
    crate::app::task::stage(pool, root, &task_id, &step, &name, &file).await?;
    let state = crate::app::task::run(pool, root, &task_id).await?;
    Ok((task_id, state, intent_id))
}

pub struct SubmitRequest<'a> {
    pub source_task: &'a str,
    pub source_step: &'a str,
    pub artifact_index: usize,
    pub account: &'a str,
    pub title: Option<&'a str>,
    /// 草稿需要封面；宿主把用户选择的图片路径传入，按摘要暂存。
    pub cover: &'a Path,
}

/// 从已审核的 article_bundle 创建 `publish.submit` 草稿任务。
/// 凭据由任务引擎在调用时从 config/accounts.json 读取并经环境变量注入，这里只校验账号已配置。
pub async fn create_submit_task(
    pool: &sqlx::SqlitePool,
    root: &Path,
    person: &str,
    req: SubmitRequest<'_>,
) -> Result<(String, String, String)> {
    let p = crate::app::person::resolve(pool, person).await?;
    let source = crate::app::task::show(pool, req.source_task).await?;
    if source.person_id != p.person_id {
        return Err(AipError::Usage("交付物不属于当前人物".into()));
    }
    if source.state != "Completed" {
        return Err(AipError::Usage(format!(
            "只有审核通过（Completed）的交付物才能提交，当前 {}",
            source.state
        )));
    }
    let step = source
        .steps
        .iter()
        .find(|s| s.step_id == req.source_step)
        .ok_or_else(|| AipError::Usage("来源步骤不存在".into()))?;
    let artifact = step.output_refs["artifacts"]
        .as_array()
        .and_then(|a| a.get(req.artifact_index))
        .ok_or_else(|| AipError::Usage("来源产物不存在".into()))?;
    if artifact["kind"] != "article_bundle" {
        return Err(AipError::Usage("草稿提交需要 article_bundle 产物".into()));
    }
    let rel = artifact["path"].as_str().unwrap_or_default();
    let sha = artifact["sha256"].as_str().unwrap_or_default();
    let file = crate::app::task::artifact_path(root, req.source_task, req.source_step, rel)?;
    if crate::ids::sha256_hex(&std::fs::read(&file)?) != sha.to_ascii_lowercase() {
        return Err(AipError::Conflict(
            "交付物已变化，请回到来源任务核对".into(),
        ));
    }
    let (capability_id, _) =
        crate::app::capability::require_provider(pool, Some(&p.person_id), "publish.submit")
            .await?;
    let spec = crate::app::operations::spec(pool, &capability_id, "publish.submit")
        .await?
        .ok_or_else(|| AipError::ConfigMissing("发布能力没有声明 publish.submit 操作".into()))?;
    let platform = match &spec {
        spec if spec.platforms.len() == 1 => spec.platforms[0].clone(),
        _ => {
            return Err(AipError::Usage(
                "该发布操作支持多个平台，请在确认时指定平台".into(),
            ))
        }
    };
    let account = text(req.account, 64, "账号引用")?;
    crate::app::accounts::credentials(root, &platform, account)?;
    if !req.cover.is_file() {
        return Err(AipError::Usage("封面文件不存在".into()));
    }
    let cover_bytes = std::fs::read(req.cover)?;
    let ext = req
        .cover
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .filter(|e| matches!(e.as_str(), "png" | "jpg" | "jpeg"))
        .ok_or_else(|| AipError::Usage("封面只支持 png、jpg".into()))?;
    if cover_bytes.is_empty() || cover_bytes.len() > 2 * 1024 * 1024 {
        return Err(AipError::Usage("封面不超过 2 MiB".into()));
    }
    let mut options = serde_json::json!({
        "platform": platform,
        "account": account,
        "visibility": "private",
    });
    if let Some(t) = req.title.map(str::trim).filter(|t| !t.is_empty()) {
        options["title"] = serde_json::json!(text(t, 64, "标题")?);
    }
    if spec.external != "publish" || !spec.account {
        return Err(AipError::PolicyDenied(
            "提交操作必须声明外部影响与账号要求".into(),
        ));
    }
    let cover_digest = crate::ids::sha256_hex(&cover_bytes);
    let intent_id =
        crate::app::intent::attach(&spec, &p.person_id, &[sha, &cover_digest], &mut options)?;
    let bundle_name = format!(
        "in/{}",
        rel.rsplit('/')
            .next()
            .filter(|n| !n.is_empty())
            .unwrap_or("article_bundle.zip")
    );
    let cover_name = format!("in/cover.{ext}");
    let request = serde_json::json!({
        "protocol": 1,
        "capability": capability_id,
        "operation": "publish.submit",
        "inputs": [
            {"kind": "article_bundle", "path": bundle_name, "sha256": sha},
            {"kind": "cover", "path": cover_name, "sha256": cover_digest}
        ],
        "options": options,
        "output_dir": "out",
    });
    let steps = crate::app::operations::task_steps(&spec, &request, false);
    let task_id = crate::app::work_thread::scope(
        crate::app::work_thread::Origin::Task(req.source_task.to_string()),
        crate::app::task::create(
            pool,
            &p.person_id,
            &format!("{platform} 草稿 · {}", source.title),
            &format!("把已审核的图文包创建为 {platform} 草稿，不群发"),
            &steps,
        ),
    )
    .await?;
    let info = crate::app::task::show(pool, &task_id).await?;
    let step = info
        .steps
        .first()
        .map(|s| s.step_id.clone())
        .ok_or_else(|| AipError::Usage("任务缺少步骤".into()))?;
    crate::app::task::stage(pool, root, &task_id, &step, &bundle_name, &file).await?;
    crate::app::task::stage(pool, root, &task_id, &step, &cover_name, req.cover).await?;
    let state = crate::app::task::run(pool, root, &task_id).await?;
    Ok((task_id, state, intent_id))
}

pub struct StatusRequest<'a> {
    pub source_task: &'a str,
    pub source_step: &'a str,
    pub artifact_index: usize,
}

/// 从已完成任务的发布回执创建只读草稿状态查询。
pub async fn create_status_task(
    pool: &sqlx::SqlitePool,
    root: &Path,
    person: &str,
    req: StatusRequest<'_>,
) -> Result<(String, String)> {
    let p = crate::app::person::resolve(pool, person).await?;
    let source = crate::app::task::show(pool, req.source_task).await?;
    if source.person_id != p.person_id || source.state != "Completed" {
        return Err(AipError::Usage(
            "只能查询当前人物已完成任务中的发布回执".into(),
        ));
    }
    let step = source
        .steps
        .iter()
        .find(|s| s.step_id == req.source_step)
        .ok_or_else(|| AipError::Usage("来源步骤不存在".into()))?;
    let artifact = step.output_refs["artifacts"]
        .as_array()
        .and_then(|a| a.get(req.artifact_index))
        .ok_or_else(|| AipError::Usage("来源回执不存在".into()))?;
    if artifact["kind"] != "publish_receipt" {
        return Err(AipError::Usage("来源产物不是发布回执".into()));
    }
    let rel = artifact["path"].as_str().unwrap_or_default();
    let sha = artifact["sha256"].as_str().unwrap_or_default();
    let file = crate::app::task::artifact_path(root, req.source_task, req.source_step, rel)?;
    let bytes = std::fs::read(&file)?;
    if crate::ids::sha256_hex(&bytes) != sha.to_ascii_lowercase() {
        return Err(AipError::Conflict("发布回执已变化，请刷新来源任务".into()));
    }
    let receipt: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|_| AipError::Usage("发布回执格式无效".into()))?;
    let (capability_id, _) =
        crate::app::capability::require_provider(pool, Some(&p.person_id), "publish.status")
            .await?;
    let spec = crate::app::operations::spec(pool, &capability_id, "publish.status")
        .await?
        .ok_or_else(|| AipError::ConfigMissing("发布能力没有声明 publish.status 操作".into()))?;
    let platform = receipt["platform"].as_str().unwrap_or_default();
    if platform.is_empty() {
        return Err(AipError::Usage("发布回执缺少平台".into()));
    }
    {
        if let Some(message) = crate::app::operations::platform_error(&spec, platform) {
            return Err(AipError::PolicyDenied(message));
        }
    }
    if !matches!(receipt["state"].as_str(), Some("draft_created" | "draft")) {
        return Err(AipError::Usage(
            "回执状态不是草稿，不能按草稿状态查询".into(),
        ));
    }
    let account = text(
        receipt["account"].as_str().unwrap_or_default(),
        64,
        "账号引用",
    )?;
    let media_id = text(
        receipt["media_id"].as_str().unwrap_or_default(),
        160,
        "media_id",
    )?;
    crate::app::accounts::credentials(root, platform, account)?;
    let request = json!({
        "protocol": 1, "capability": capability_id, "operation": "publish.status",
        "inputs": [], "options": {"platform":platform, "account":account, "media_id":media_id},
        "output_dir":"out"
    });
    let steps = crate::app::operations::task_steps(&spec, &request, false);
    let task_id = crate::app::work_thread::scope(
        crate::app::work_thread::Origin::Task(req.source_task.to_string()),
        crate::app::task::create(
            pool,
            &p.person_id,
            &format!(
                "{platform} 草稿状态 · {}",
                receipt["title"].as_str().unwrap_or(media_id)
            ),
            &format!("只读查询 {platform} 草稿状态，不发布、不修改草稿"),
            &steps,
        ),
    )
    .await?;
    let state = crate::app::task::run(pool, root, &task_id).await?;
    Ok((task_id, state))
}
