//! Connect a reviewed document with a person-authorized local renderer.
//! The producing plugin validates its domain model. The host binds the reviewed
//! text, renderer, identity and remote consent before staging any voice files.
use super::{capability, file_task, identity, runtime_lock, script_review, speech, task};
use crate::{
    core::timeline,
    error::{AipError, Result},
    ids,
};
use serde_json::{json, Value};
use sqlx::SqlitePool;
use std::path::Path;

struct Plan {
    document: String,
    assets: Vec<String>,
    action: String,
    renderer: String,
    title: String,
    voice: speech::SpeechPlan,
    summary: Value,
}

fn lines(review: &Value, layout: &capability::NarrationLayout) -> Option<Vec<String>> {
    if !matches!(review["status"].as_str(), Some("pending" | "accepted")) {
        return None;
    }
    let doc: Value = serde_json::from_str(review["body"].as_str()?).ok()?;
    layout.extract(&doc)
}

async fn prepare(
    pool: &SqlitePool,
    root: &Path,
    pid: &str,
    review: &Value,
) -> Result<Option<Plan>> {
    let kind = review["artifact_kind"].as_str().unwrap_or_default();
    let mut found = None;
    for cap in capability::usable(pool, Some(pid)).await? {
        for (op, spec) in &cap.manifest.operation_specs {
            if spec.narrated_source.as_deref() != Some(kind) {
                continue;
            }
            let layout = spec.narration_layout.clone().unwrap_or_default();
            let Some(lines) = lines(review, &layout) else {
                continue;
            };
            if found.is_some() {
                return Err(AipError::Conflict(
                    "多个渲染能力匹配，请为人物只加载一个。".into(),
                ));
            }
            found = Some((
                layout.document,
                spec.input_kinds[1..spec.input_kinds.len() - 1].to_vec(),
                lines,
                cap.manifest.id.clone(),
                op.clone(),
                spec.title.clone().unwrap_or_else(|| op.clone()),
                capability::manifest_sha256(&cap)?,
            ));
        }
    }
    let Some((document, assets, lines, renderer, action, title, pin)) = found else {
        if lines(review, &Default::default()).is_some() {
            return Err(AipError::ConfigMissing(
                "未加载与此作品匹配的配音渲染能力。".into(),
            ));
        }
        return Ok(None);
    };
    let voice = speech::prepare(pool, root, pid, lines).await?;
    let mut summary = voice.summary().clone();
    summary["required_assets"] = json!(assets);
    summary["renderer"] = json!(renderer);
    summary["operation"] = json!(action);
    summary["digest"] = json!(ids::sha256_hex(&serde_json::to_vec(&json!([
        summary,
        review["sha256"],
        pin
    ]))?));
    Ok(Some(Plan {
        document,
        assets,
        action,
        renderer,
        title,
        voice,
        summary,
    }))
}

pub async fn preview(
    pool: &SqlitePool,
    root: &Path,
    pid: &str,
    review: &Value,
) -> Result<Option<Value>> {
    Ok(prepare(pool, root, pid, review).await?.map(|p| p.summary))
}

fn permitted(setting: &Value, service: &Value, plan: &Value) -> bool {
    setting["enabled"] == true
        && setting["interactive"] == true
        && service["fingerprint"].is_string()
        && setting["service"] == *service
        && service["name"] == plan["provider"]
        && matches!(plan["characters"].as_u64(), Some(1..=600))
}

/// A checkpoint carries no authorization. Every retry re-enters the Auto checks.
pub async fn resumable(pool: &SqlitePool, pid: &str, tid: &str, digest: &str) -> Result<bool> {
    Ok(sqlx::query_scalar::<_, i64>(
        "SELECT EXISTS(SELECT 1 FROM narration_resume n JOIN tasks t USING(task_id)
      WHERE n.person_id=? AND t.person_id=n.person_id AND t.state='Completed'
      AND n.task_id=? AND n.plan_digest=? AND NOT EXISTS
      (SELECT 1 FROM conversation_work w WHERE w.parent_task=n.task_id))",
    )
    .bind(pid)
    .bind(tid)
    .bind(digest)
    .fetch_one(pool)
    .await?
        == 1)
}

pub(super) async fn checkpoint(
    db: &mut sqlx::SqliteConnection,
    pid: &str,
    tid: &str,
    digest: &str,
) -> Result<()> {
    sqlx::query("INSERT INTO narration_resume(task_id,person_id,plan_digest,created_at) VALUES(?,?,?,?) ON CONFLICT(task_id) DO NOTHING")
        .bind(tid).bind(pid).bind(digest).bind(ids::now_iso()).execute(db).await?;
    Ok(())
}

async fn pin_resume(pool: &SqlitePool, pid: &str, tid: &str, digest: &str) -> Result<()> {
    checkpoint(&mut *pool.acquire().await?, pid, tid, digest).await?;
    if !resumable(pool, pid, tid, digest).await? {
        return Err(AipError::Conflict(
            "原配音方案已变化或已创建后续任务，请查看会话记录。".into(),
        ));
    }
    Ok(())
}

async fn eligible(pool: &SqlitePool, pid: &str, tid: &str, pending: bool) -> Result<bool> {
    let setting = super::production::auto_setting(pool, pid).await?;
    if setting["enabled"] != true || setting["interactive"] != true {
        return Ok(false);
    }
    let Some(cid) = super::work_thread::task_conversation(pool, pid, tid).await? else {
        return Ok(false);
    };
    let rows: Vec<String> = sqlx::query_scalar(include_str!("production_progress.sql"))
        .bind(&cid)
        .bind(pid)
        .fetch_all(pool)
        .await?;
    if !rows.iter().any(|r| {
        serde_json::from_str::<Value>(r).is_ok_and(|v| {
            v["proposal_task"] == tid
                && v["proposal_review"] == if pending { "pending" } else { "accepted" }
                && v["source_recorded"] == 1
                && v["proposal_state"]
                    == if pending {
                        "ReviewRequired"
                    } else {
                        "Completed"
                    }
        })
    }) {
        return Ok(false);
    }
    Ok(true)
}

/// Pin the exact approved plan in the review transaction, without remote I/O.
pub async fn accept_review(
    pool: &SqlitePool,
    root: &Path,
    pid: &str,
    tid: &str,
    sha: Option<&str>,
    revision: Option<i64>,
) -> Result<()> {
    let mut digest = None;
    if sha.is_some() && revision.is_some() && eligible(pool, pid, tid, true).await? {
        let review = script_review::review(pool, root, tid, None, None).await?;
        if review["sha256"].as_str() == sha {
            if let Ok(Some(plan)) = preview(pool, root, pid, &review).await {
                digest = plan["digest"].as_str().map(str::to_owned);
            }
        }
    }
    task::accept_with_checkpoint(pool, tid, sha, revision, digest.as_deref()).await
}

/// Invoked on acceptance or an explicit retry, never on page load.
pub async fn after_accept(
    pool: &SqlitePool,
    root: &Path,
    pid: &str,
    tid: &str,
) -> Result<Option<String>> {
    if !eligible(pool, pid, tid, false).await? {
        return Ok(None);
    }
    let setting = super::production::auto_setting(pool, pid).await?;
    let review = script_review::review(pool, root, tid, None, None).await?;
    let plan = preview(pool, root, pid, &review)
        .await?
        .ok_or_else(|| AipError::Usage("作品缺少分镜".into()))?;
    let service = super::production::auto_service(pool, root, pid).await?;
    if !permitted(&setting, &service, &plan) {
        return Err(AipError::PolicyDenied("配音超出 Auto 授权范围".into()));
    }
    let local = capability::usable(pool, Some(pid))
        .await?
        .into_iter()
        .any(|c| {
            plan["renderer"] == c.manifest.id
                && c.manifest.operation_specs.iter().any(|(id, s)| {
                    plan["operation"] == id.as_str() && s.external == "none" && !s.account
                })
        });
    if !local {
        return Err(AipError::PolicyDenied("Auto 仅支持本地渲染".into()));
    }
    let (id, _) = render_impl(
        pool,
        root,
        pid,
        tid,
        review["sha256"].as_str().unwrap_or_default(),
        plan["digest"].as_str().unwrap_or_default(),
        true,
        true,
    )
    .await?;
    Ok(Some(id))
}

pub async fn render(
    pool: &SqlitePool,
    root: &Path,
    pid: &str,
    tid: &str,
    sha: &str,
    confirmed: &str,
    allow_remote: bool,
) -> Result<(String, String)> {
    render_impl(pool, root, pid, tid, sha, confirmed, allow_remote, false).await
}

async fn render_impl(
    pool: &SqlitePool,
    root: &Path,
    pid: &str,
    tid: &str,
    sha: &str,
    confirmed: &str,
    allow_remote: bool,
    auto: bool,
) -> Result<(String, String)> {
    let _shared = runtime_lock::shared(root)?;
    let _lease = runtime_lock::reserve(root, pid)?;
    let person = super::person::resolve(pool, pid).await?;
    let info = task::show(pool, tid).await?;
    if info.person_id != pid || !matches!(info.state.as_str(), "ReviewRequired" | "Completed") {
        return Err(AipError::PolicyDenied("人物或源任务状态不匹配。".into()));
    }
    let review = script_review::review(pool, root, tid, None, None).await?;
    let source = review["body"].as_str().unwrap_or_default();
    if !allow_remote || review["sha256"] != sha || ids::sha256_hex(source.as_bytes()) != sha {
        return Err(AipError::PolicyDenied(
            "请核对源版本并确认配音授权。".into(),
        ));
    }
    let plan = prepare(pool, root, pid, &review)
        .await?
        .ok_or_else(|| AipError::Usage("作品没有可用的分镜稿。".into()))?;
    if plan.summary["digest"] != confirmed {
        return Err(AipError::Conflict(
            "配音方案已变化，请刷新后重新确认。".into(),
        ));
    }
    let head = timeline::head(pool, pid, &person.current_branch).await?;
    let dir = tempfile::tempdir()?;
    let profile = identity::stage(pool, root, pid, head.as_deref(), dir.path(), true)
        .await?
        .ok_or_else(|| AipError::ConfigMissing("请先保存人物品牌素材。".into()))?;
    if auto {
        let setting = super::production::auto_setting(pool, pid).await?;
        let service = super::production::auto_service(pool, root, pid).await?;
        let prior: i64 =
            sqlx::query_scalar("SELECT count(*) FROM conversation_work WHERE parent_task=?")
                .bind(tid)
                .fetch_one(pool)
                .await?;
        if prior > 0
            || review["status"] != "accepted"
            || !permitted(&setting, &service, &plan.summary)
        {
            return Err(AipError::Conflict("已有后续任务或授权发生变化".into()));
        }
    }
    if auto {
        pin_resume(pool, pid, tid, confirmed).await?;
    }
    let clips = plan
        .voice
        .render(
            pool,
            root,
            plan.voice.summary()["digest"].as_str().unwrap_or_default(),
            allow_remote,
        )
        .await?;
    let current = script_review::review(pool, root, tid, None, None).await?;
    if current != review
        || head != timeline::head(pool, pid, &person.current_branch).await?
        || super::person::resolve(pool, pid).await?.current_branch != person.current_branch
        || !preview(pool, root, pid, &current)
            .await?
            .is_some_and(|v| v["digest"] == confirmed)
    {
        return Err(AipError::Conflict(
            "人物、作品或渲染能力已变化，请重新确认。".into(),
        ));
    }
    tokio::fs::write(dir.path().join(&plan.document), source).await?;
    let mut paths = vec![(plan.document.clone(), "document")];
    for role in &plan.assets {
        paths.push((format!("identity-{role}"), role.as_str()));
    }
    for (i, bytes) in clips.iter().enumerate() {
        let name = format!("voice-{i}.mp3");
        tokio::fs::write(dir.path().join(&name), bytes).await?;
        paths.push((name, "voice"));
    }
    let files: Vec<_> = paths
        .iter()
        .map(|(name, kind)| (format!("in/{name}"), dir.path().join(name), *kind))
        .collect();
    let inputs: Vec<_> = files
        .iter()
        .map(|(name, path, kind)| (name.clone(), path.as_path(), *kind))
        .collect();
    let options = json!({"source_task":tid,"source_sha256":sha,"brand":profile["brand"],"commit":head,"speech":plan.voice.summary(),"confirmation":confirmed,"title":plan.title});
    super::work_thread::scope(
        super::work_thread::Origin::Task(tid.into()),
        file_task::execute(
            pool,
            root,
            pid,
            &plan.renderer,
            &plan.action,
            options,
            &inputs,
            true,
        ),
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn script_is_ordered_and_never_filled_from_examples() {
        let mut review =
            json!({"status":"pending","body":r#"{"shots":[{"text":"甲"},{"text":"乙"}]}"#});
        assert_eq!(lines(&review, &Default::default()).unwrap(), ["甲", "乙"]);
        review["status"] = json!("returned");
        assert!(lines(&review, &Default::default()).is_none());
        review["status"] = json!("accepted");
        for body in ["{}", r#"{"shots":[]}"#, r#"{"shots":[{"text":"甲"},{}]}"#] {
            review["body"] = json!(body);
            assert!(lines(&review, &Default::default()).is_none());
        }
    }
}

#[test]
fn auto_scope_requires_explicit_interactive_permission_and_bound_service() {
    let service = json!({"name":"bound","fingerprint":"current"});
    let mut setting = json!({"enabled":true,"service":service});
    let mut plan = json!({"provider":"bound","characters":600});
    assert!(!permitted(&setting, &service, &plan));
    setting["interactive"] = json!(true);
    assert!(permitted(&setting, &service, &plan));
    assert!(!permitted(
        &setting,
        &json!({"name":"bound","fingerprint":"changed"}),
        &plan
    ));
    for n in [0, 601] {
        plan["characters"] = json!(n);
        assert!(!permitted(&setting, &service, &plan));
    }
    plan["characters"] = json!(1);
    setting["enabled"] = json!(false);
    assert!(!permitted(&setting, &service, &plan));
}

#[tokio::test]
async fn resume_is_pinned_across_restart_and_stops_at_child() {
    let root = tempfile::tempdir().unwrap();
    let url = format!(
        "sqlite://{}?mode=rwc",
        root.path().join("resume.db").display()
    );
    let pool = SqlitePool::connect(&url).await.unwrap();
    sqlx::raw_sql(
        "CREATE TABLE people(person_id TEXT PRIMARY KEY);
      CREATE TABLE tasks(task_id TEXT PRIMARY KEY,person_id TEXT,state TEXT);
      CREATE TABLE conversation_work(parent_task TEXT);
      INSERT INTO people VALUES('p');
      INSERT INTO tasks VALUES('t','p','Completed');",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::raw_sql(include_str!("../../migrations/0047_narration_resume.sql"))
        .execute(&pool)
        .await
        .unwrap();
    let mut tx = pool.begin().await.unwrap();
    checkpoint(&mut tx, "p", "t", "discarded").await.unwrap();
    tx.rollback().await.unwrap();
    assert!(!resumable(&pool, "p", "t", "discarded").await.unwrap());
    let mut tx = pool.begin().await.unwrap();
    checkpoint(&mut tx, "p", "t", "original").await.unwrap();
    tx.commit().await.unwrap();
    pool.close().await;
    let pool = SqlitePool::connect(&url).await.unwrap();
    assert!(resumable(&pool, "p", "t", "original").await.unwrap());
    assert!(!resumable(&pool, "other", "t", "original").await.unwrap());
    assert!(pin_resume(&pool, "p", "t", "changed").await.is_err());
    pin_resume(&pool, "p", "t", "original").await.unwrap();
    sqlx::query("INSERT INTO conversation_work VALUES('t')")
        .execute(&pool)
        .await
        .unwrap();
    assert!(pin_resume(&pool, "p", "t", "original").await.is_err());
}
