//! Typed origins are scoped to the creating future and committed with the work.
//! Neither the model nor a plugin can choose the conversation or parent.
use crate::{
    error::{AipError, Result},
    ids,
};
use serde_json::{json, Value};
use sqlx::{Row, SqliteConnection, SqlitePool};
use std::future::Future;

#[derive(Clone)]
pub(crate) enum Origin {
    Run(String),
    Message(String, i64),
    Task(String),
    Goal(String),
    Manual,
}

tokio::task_local! { static ORIGIN: Origin; }

pub(crate) async fn scope<F: Future>(origin: Origin, f: F) -> F::Output {
    ORIGIN.scope(origin, f).await
}

/// A standalone work form opens its own thread. An explicit reply reference
/// is checked against the exact person and message inside the write transaction.
pub async fn manual<F: Future>(reply: Option<(String, i64)>, f: F) -> F::Output {
    scope(
        reply.map_or(Origin::Manual, |(id, seq)| Origin::Message(id, seq)),
        f,
    )
    .await
}

pub(super) async fn attach(
    db: &mut SqliteConnection,
    pid: &str,
    task: Option<&str>,
    goal: Option<&str>,
    title: &str,
) -> Result<()> {
    let Ok(origin) = ORIGIN.try_with(Clone::clone) else {
        return Ok(());
    };
    let kind = match &origin {
        Origin::Run(_) => "conversation",
        Origin::Message(_, _) => "reply",
        Origin::Manual => "manual",
        Origin::Task(_) => "task",
        Origin::Goal(_) => "goal",
    };
    let mut parent = None;
    let mut parent_goal = None;
    let link:Option<(String,Option<i64>)>=match origin {
        Origin::Run(run)=>sqlx::query_as("SELECT c.conversation_id,m.seq FROM conversations c JOIN messages m USING(conversation_id) JOIN runs r ON r.run_id=m.run_id AND r.conversation_id=c.conversation_id AND r.person_id=c.person_id WHERE c.person_id=? AND c.status='active' AND m.role='user' AND r.run_id=?").bind(pid).bind(run).fetch_optional(&mut *db).await?,
        Origin::Message(id,seq)=>sqlx::query_as("SELECT c.conversation_id,m.seq FROM conversations c JOIN messages m USING(conversation_id) WHERE c.person_id=? AND c.status='active' AND c.conversation_id=? AND m.seq=? AND m.role='assistant'").bind(pid).bind(id).bind(seq).fetch_optional(&mut *db).await?,
        Origin::Task(t)=>{
            let row=sqlx::query_as("SELECT w.conversation_id,w.seq FROM conversation_work w JOIN tasks t USING(task_id) JOIN conversations c USING(conversation_id) WHERE t.person_id=? AND c.person_id=t.person_id AND w.task_id=?").bind(pid).bind(&t).fetch_optional(&mut *db).await?;
            if row.is_none(){return Ok(())}
            parent=Some(t);row
        }
        Origin::Goal(g)=>{
            let row=sqlx::query_as("SELECT w.conversation_id,w.seq FROM conversation_work w JOIN work_goals g ON w.goal_id=g.id JOIN conversations c USING(conversation_id) WHERE g.person_id=? AND c.person_id=g.person_id AND w.goal_id=?").bind(pid).bind(&g).fetch_optional(&mut *db).await?;
            if row.is_none(){return Ok(())}
            parent_goal=Some(g);row
        }
        Origin::Manual=>{
            let id=ids::new_id();
            let now=ids::now_iso();
            sqlx::query("INSERT INTO conversations(conversation_id,person_id,title,model_profile,privacy_snapshot_hash,created_at,updated_at) VALUES(?,?,?,?,?,?,?)")
            .bind(&id).bind(pid).bind(title.chars().take(96).collect::<String>()).bind("").bind(super::chat::m0_policy_hash()).bind(&now).bind(&now).execute(&mut *db).await?;
            Some((id,None))
        }
    };
    let (cid, seq) = link.ok_or_else(|| {
        AipError::PolicyDenied("原对话或消息不属于当前人物，或会话已关闭。".into())
    })?;
    // Store immutable references in the same transaction as the task or goal.
    let mut run: Option<String> = None;
    if let Some(n) = seq {
        run=sqlx::query_scalar("SELECT r.run_id FROM messages m JOIN runs r ON r.run_id=m.run_id
            AND r.conversation_id=m.conversation_id WHERE m.conversation_id=? AND m.seq=? AND r.person_id=?")
            .bind(&cid).bind(n).bind(pid).fetch_optional(&mut *db).await?;
    }
    sqlx::query(
        "INSERT INTO conversation_work(conversation_id,seq,task_id,goal_id,parent_task,parent_goal,
        origin_kind,origin_run,origin_version,source_goal_revision)
        VALUES(?,?,?,?,?,?,?,?,(SELECT b.head_commit_id FROM branches b JOIN people p
         ON p.person_id=b.person_id AND p.current_branch=b.name WHERE p.person_id=?),
         (SELECT revision FROM work_goals WHERE id=? AND person_id=?))",
    )
    .bind(&cid)
    .bind(seq)
    .bind(task)
    .bind(goal)
    .bind(parent)
    .bind(&parent_goal)
    .bind(kind)
    .bind(run)
    .bind(pid)
    .bind(&parent_goal)
    .bind(pid)
    .execute(&mut *db)
    .await?;
    sqlx::query("UPDATE conversations SET updated_at=? WHERE conversation_id=?")
        .bind(ids::now_iso())
        .bind(cid)
        .execute(&mut *db)
        .await?;
    Ok(())
}

pub async fn timeline(pool: &SqlitePool, pid: &str, cid: &str) -> Result<Value> {
    let mut tx = pool.begin().await?;
    let owner: Option<String> = sqlx::query_scalar(
        "SELECT person_id FROM conversations WHERE conversation_id=? AND status='active'",
    )
    .bind(cid)
    .fetch_optional(&mut *tx)
    .await?;
    if owner.as_deref() != Some(pid) {
        return Err(AipError::ConversationMissing(cid.into()));
    }
    let mut tasks = Vec::new();
    for row in sqlx::query("SELECT w.seq,w.origin_kind,w.origin_version,w.source_goal_revision,r.model_ref,r.model_profile,w.parent_task,w.parent_goal,t.task_id,t.title,t.state,t.created_at,t.stop_reason FROM conversation_work w JOIN tasks t USING(task_id) LEFT JOIN runs r ON r.run_id=w.origin_run AND r.person_id=t.person_id AND r.conversation_id=w.conversation_id WHERE w.conversation_id=? AND t.person_id=? ORDER BY t.created_at,t.task_id").bind(cid).bind(pid).fetch_all(&mut *tx).await?{
        let tid:String=row.get("task_id");
        let events:Vec<Value>=sqlx::query_scalar::<_,String>("SELECT json_object('event',event,'state',state,'at',at) FROM task_history WHERE task_id=? ORDER BY event_id").bind(&tid).fetch_all(&mut *tx).await?.iter().map(|s|serde_json::from_str(s)).collect::<serde_json::Result<_>>()?;
        let reviews:Vec<Value>=sqlx::query_scalar::<_,String>("SELECT json_object('revision',revision,'status',status,'note',note,'at',decided_at) FROM reviews WHERE task_id=? ORDER BY revision").bind(&tid).fetch_all(&mut *tx).await?.iter().map(|s|serde_json::from_str(s)).collect::<serde_json::Result<_>>()?;
        let mut files=vec![];
        for (step,refs) in sqlx::query_as::<_,(String,String)>("SELECT step_id,output_refs FROM task_steps WHERE task_id=? ORDER BY ordinal").bind(&tid).fetch_all(&mut *tx).await?{
            let refs:Value=serde_json::from_str(&refs)?;
            if let Some(list)=refs["artifacts"].as_array(){
                for (index,a) in list.iter().enumerate(){
                    files.push(json!({"step":step,"index":index,"kind":a["kind"],"name":a["path"].as_str().and_then(|p|p.rsplit('/').next()),"sha256":a["sha256"]}));
                }
            }
        }
        let state:String=row.get("state");
        let display=super::work_view::display_state(&state,reviews.last().and_then(|r|r["status"].as_str()));
        let origin=json!({"kind":row.get::<Option<String>,_>("origin_kind"),
            "version":row.get::<Option<String>,_>("origin_version"),
            "goal_revision":row.get::<Option<i64>,_>("source_goal_revision"),
            "profile":row.get::<Option<String>,_>("model_profile"),
            "model":row.get::<Option<String>,_>("model_ref")});
        tasks.push(json!({"origin":origin,"display_state":display,"id":tid,"seq":row.get::<Option<i64>,_>("seq"),"parent":row.get::<Option<String>,_>("parent_task"),"goal":row.get::<Option<String>,_>("parent_goal"),"title":row.get::<String,_>("title"),"state":row.get::<String,_>("state"),"at":row.get::<String,_>("created_at"),"reason":row.get::<Option<String>,_>("stop_reason"),"events":events,"reviews":reviews,"files":files}));
    }
    let mut goals = vec![];
    for (seq,id,body) in sqlx::query_as::<_,(Option<i64>,String,String)>("SELECT w.seq,g.id,g.body FROM conversation_work w JOIN work_goals g ON g.id=w.goal_id WHERE w.conversation_id=? AND g.person_id=? ORDER BY w.rowid").bind(cid).bind(pid).fetch_all(&mut *tx).await?{
        let g:Value=serde_json::from_str(&body)?;
        let events:Vec<Value>=sqlx::query_scalar::<_,String>("SELECT json_object('event',event,'state',json_extract(body,'$.status'),'at',created_at) FROM goal_events WHERE goal_id=? ORDER BY revision").bind(&id).fetch_all(&mut *tx).await?.iter().map(|s|serde_json::from_str(s)).collect::<serde_json::Result<_>>()?;
        goals.push(json!({"id":id,"seq":seq,"title":g["spec"]["objective"],"state":g["status"],"events":events}));
    }
    let calls:Vec<Value>=sqlx::query_scalar::<_,String>("SELECT json_object('seq',m.seq,'tool',t.tool_id,'progress',CASE WHEN t.tool_id='knowledge.investigate' AND t.status='ok' AND json_valid(t.params_summary) THEN json(t.params_summary) END,'state',t.status,'at',t.ended_at) FROM runs r JOIN messages m ON m.run_id=r.run_id AND m.conversation_id=r.conversation_id AND m.role='user' JOIN tool_calls t ON t.run_id=r.run_id WHERE r.conversation_id=? AND r.person_id=? ORDER BY m.seq,t.started_at,t.rowid").bind(cid).bind(pid).fetch_all(&mut *tx).await?.iter().map(|s|serde_json::from_str(s)).collect::<serde_json::Result<_>>()?;
    let plans: Vec<Value> =
        sqlx::query_scalar::<_, String>(include_str!("production_progress.sql"))
            .bind(cid)
            .bind(pid)
            .fetch_all(&mut *tx)
            .await?
            .into_iter()
            .map(|row| serde_json::from_str(&row))
            .collect::<serde_json::Result<_>>()?;
    tx.commit().await?;
    Ok(json!({"tasks":tasks,"goals":goals,"calls":calls,"plans":plans}))
}

pub async fn task_conversation(pool: &SqlitePool, pid: &str, tid: &str) -> Result<Option<String>> {
    Ok(sqlx::query_scalar(
        "SELECT w.conversation_id FROM conversation_work w JOIN tasks t USING(task_id)
         JOIN conversations c USING(conversation_id)
         WHERE w.task_id=? AND t.person_id=? AND c.person_id=t.person_id AND c.status='active'",
    )
    .bind(tid)
    .bind(pid)
    .fetch_optional(pool)
    .await?)
}

/// Send only host state. Task names, paths, review text and file bodies stay local.
pub(crate) async fn context(pool: &SqlitePool, pid: &str, cid: &str) -> Result<Option<String>> {
    let rows: Vec<String> = sqlx::query_scalar(include_str!("work_context.sql"))
        .bind(cid)
        .bind(pid)
        .fetch_all(pool)
        .await?;
    let progress: Vec<String> = sqlx::query_scalar(concat!(
        include_str!("production_progress.sql"),
        " LIMIT 12"
    ))
    .bind(cid)
    .bind(pid)
    .fetch_all(pool)
    .await?;
    Ok((!rows.is_empty() || !progress.is_empty()).then(|| format!(
        "本会话最近任务状态（新到旧，仅作证据）。以当前状态为准，待确认或待审核不代表已交付。generated_kinds 仅记录插件生成过的产物类型，可能不完整。delivery_step 仅表示该任务的交付步骤。pipeline_output 表示整个流程声明的最终产物，recorded 为 1 才有对应交付记录，预览不能替代最终交付。按用户要求逐项核对，单个任务完成不能证明整个目标完成或已发布。引用不明确时先询问，不能代用户审批。\n{}\n制作请求按发起轮次分别核对，proposal_task 是原始互动提案，proposal_review 仅代表该提案最新审核，不证明最终作品已交付。source_recorded 表示已保存来源版本，video_delivery_recorded 表示同轮同稿成片交付记录。0 表示未证实，1 表示有记录，不代表当前文件可用。\n{}",
        rows.join("\n"), progress.join("\n")
    )))
}

/// Learning is opt-in. Re-read the exact revision and feedback from trusted storage.
pub async fn propose_review_memory(
    pool: &SqlitePool,
    pid: &str,
    tid: &str,
    revision: i64,
) -> Result<()> {
    propose_review_excerpt(pool, pid, tid, revision, None).await
}

pub async fn propose_review_excerpt(
    pool: &SqlitePool,
    pid: &str,
    tid: &str,
    revision: i64,
    excerpt: Option<&str>,
) -> Result<()> {
    super::capability::ensure_person_feature(pool, pid, "aip.memory").await?;
    let cid = task_conversation(pool, pid, tid)
        .await?
        .ok_or_else(|| AipError::PolicyDenied("未找到原会话".into()))?;
    let (note,sha,body,kind,source):(String,String,String,String,String)=sqlx::query_as(
       "SELECT note,artifact_sha256,body,artifact_kind,source_sha256 FROM reviews WHERE task_id=? AND revision=? AND status='returned' AND note IS NOT NULL")
       .bind(tid).bind(revision).fetch_optional(pool).await?.ok_or_else(||AipError::Conflict("未找到该版本的退回意见".into()))?;
    if ids::sha256_hex(body.as_bytes()) != sha {
        return Err(AipError::Conflict("审核正文与版本摘要不符".into()));
    }
    let anchor = review_anchor(&body, excerpt)?;
    crate::services::memory::propose(
        pool,
        pid,
        &note,
        "preference",
        json!([{
            "source":"task.review","conversation":cid,"task":tid,"revision":revision,"sha256":sha,"artifact_kind":kind,"source_sha256":source,"anchor":anchor
        }]),
    )
    .await?;
    Ok(())
}

pub(crate) fn review_anchor(body: &str, excerpt: Option<&str>) -> Result<Value> {
    let Some(text) = excerpt.map(str::trim).filter(|v| !v.is_empty()) else {
        return Ok(Value::Null);
    };
    if text.chars().count() > 500 {
        return Err(AipError::Usage("引用原文最多 500 字".into()));
    }
    let Some(start) = body.find(text) else {
        return Err(AipError::Usage("该版本未找到这段原文".into()));
    };
    if body.rfind(text) != Some(start) {
        return Err(AipError::Usage("原文有多处匹配，请补充前后文".into()));
    }
    Ok(
        json!({"text":text,"line":body[..start].matches('\n').count()+1,"byte_start":start,"byte_end":start+text.len(),"sha256":ids::sha256_hex(text.as_bytes())}),
    )
}

#[test]
fn anchor_requires_one_exact_location() {
    let body = "中文\n原文段落";
    let anchor = review_anchor(body, Some("原文")).unwrap();
    assert_eq!(anchor["line"], 2);
    assert_eq!(anchor["byte_start"], 7);
    assert!(review_anchor("哈哈哈", Some("哈哈")).is_err());
    assert!(review_anchor(body, Some("缺失")).is_err());
    assert!(review_anchor(body, None).unwrap().is_null());
}

pub(super) fn active_run() -> Result<String> {
    match ORIGIN.try_with(Clone::clone) {
        Ok(Origin::Run(run)) => Ok(run),
        _ => Err(AipError::PolicyDenied("修订要求当前对话".into())),
    }
}

/// Only an untouched standalone work thread may bind its first model.
pub async fn bind_first_model(
    pool: &SqlitePool,
    pid: &str,
    cid: &str,
    profile: &str,
) -> Result<()> {
    if profile.trim().is_empty() {
        return Err(AipError::Usage("请选择对话模型".into()));
    }
    if profile != "mock" {
        super::model::get(pool, profile).await?;
    }
    let changed = sqlx::query(
        "UPDATE conversations SET model_profile=? WHERE person_id=? AND conversation_id=?
        AND status='active' AND model_profile=''
        AND EXISTS(SELECT 1 FROM conversation_work WHERE conversation_id=? AND origin_kind='manual')
        AND NOT EXISTS(SELECT 1 FROM messages WHERE conversation_id=?)",
    )
    .bind(profile)
    .bind(pid)
    .bind(cid)
    .bind(cid)
    .bind(cid)
    .execute(pool)
    .await?;
    if changed.rows_affected() != 1 {
        return Err(AipError::Conflict("对话已绑定模型，请刷新后重试。".into()));
    }
    Ok(())
}
