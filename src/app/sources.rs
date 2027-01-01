//! Explicit single-file Git subscriptions. Never fetch, checkout or follow working-tree files.
use super::{citations::git_object, document::SearchHit};
use crate::{
    error::{AipError, Result},
    ids,
};
use serde_json::Value;
use sqlx::SqlitePool;
use std::path::Path;

fn invalid() -> AipError {
    AipError::Usage(
        "请选择本地 Git 仓库中已提交的 Markdown、TXT、C、H 或 Rust 文件（最多 1 MiB）".into(),
    )
}

pub async fn list(pool: &SqlitePool, pid: &str) -> Result<Vec<Value>> {
    let rows:Vec<String>=sqlx::query_scalar("SELECT json_object('id',id,'repo',repo,'path',path,'head',head,'revision',revision,'share',share) FROM learning_sources WHERE person_id=? ORDER BY path").bind(pid).fetch_all(pool).await?;
    rows.iter().map(|s| Ok(serde_json::from_str(s)?)).collect()
}

pub async fn bind(pool: &SqlitePool, pid: &str, repo: &str, path: &str, share: bool) -> Result<()> {
    let root = Path::new(repo);
    if !root.is_absolute()
        || !root.join(".git").exists()
        || path.split('/').any(|s| s.is_empty() || s.starts_with('.'))
        || path.contains([':', '\\'])
        || path.chars().any(char::is_control)
        || !matches!(
            path.rsplit('.').next(),
            Some("md" | "txt" | "c" | "h" | "rs")
        )
    {
        return Err(invalid());
    }
    let repo = root
        .canonicalize()?
        .to_str()
        .ok_or_else(invalid)?
        .to_owned();
    let (head, digest, body) = read(&repo, path, "").await?;
    let result=sqlx::query("INSERT INTO learning_sources VALUES(?,?,?,?,?,?,1,?,?) ON CONFLICT(person_id,repo,path) DO NOTHING").bind(ids::new_id()).bind(pid).bind(repo).bind(path).bind(share).bind(head).bind(digest).bind(body.ok_or_else(invalid)?).execute(pool).await?;
    if result.rows_affected() == 0 {
        return Err(AipError::Conflict("已添加该来源".into()));
    }
    Ok(())
}

async fn read(repo: &str, path: &str, old: &str) -> Result<(String, String, Option<String>)> {
    let root = Path::new(repo);
    if root.canonicalize()? != root || !root.join(".git").exists() {
        return Err(invalid());
    }
    let parse = |b: Vec<u8>| String::from_utf8(b).map_err(|_| invalid());
    let out = tokio::process::Command::new("git")
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("GIT_ALLOW_PROTOCOL", "")
        .env("GIT_NO_LAZY_FETCH", "1")
        .arg("-C")
        .arg(root)
        .args(["rev-parse", "--verify", "HEAD^{commit}"])
        .output()
        .await?;
    if !out.status.success() {
        return Err(invalid());
    }
    let head = parse(out.stdout)?.trim().to_string();
    if head == old {
        return Ok((head, String::new(), None));
    }
    let spec = format!("{head}:{path}");
    let size = parse(git_object(root, "-s", &spec).await?)?
        .trim()
        .parse::<usize>()
        .map_err(|_| invalid())?;
    if size > 1048576 {
        return Err(invalid());
    }
    let bytes = git_object(root, "blob", &spec).await?;
    if bytes.len() != size || bytes.contains(&0) {
        return Err(invalid());
    }
    Ok((head, ids::sha256_hex(&bytes), Some(parse(bytes)?)))
}

pub async fn update(pool: &SqlitePool, pid: &str, id: &str, revoke: bool) -> Result<()> {
    let missing = || AipError::Conflict("来源不存在或已变更，请刷新".into());
    if revoke {
        if sqlx::query("DELETE FROM learning_sources WHERE id=? AND person_id=?")
            .bind(id)
            .bind(pid)
            .execute(pool)
            .await?
            .rows_affected()
            == 0
        {
            return Err(missing());
        }
        return Ok(());
    }
    let (repo, path, old): (String, String, String) =
        sqlx::query_as("SELECT repo,path,head FROM learning_sources WHERE id=? AND person_id=?")
            .bind(id)
            .bind(pid)
            .fetch_optional(pool)
            .await?
            .ok_or_else(missing)?;
    let (head, digest, body) = read(&repo, &path, &old).await?;
    if let Some(body) = body {
        if sqlx::query("UPDATE learning_sources SET head=?,revision=revision+(digest<>?),digest=?,body=? WHERE id=? AND person_id=? AND head=?").bind(head).bind(&digest).bind(&digest).bind(body).bind(id).bind(pid).bind(old).execute(pool).await?.rows_affected()==0{return Err(missing());}
    }
    Ok(())
}

pub async fn search(
    pool: &SqlitePool,
    pid: &str,
    q: &str,
    limit: usize,
    local: bool,
) -> Result<Vec<SearchHit>> {
    let rows:Vec<(String,String,String,i64,String)>=sqlx::query_as("SELECT id,path,head,revision,body FROM learning_sources WHERE person_id=? AND (share=1 OR ?) AND instr(lower(body),lower(?))>0 ORDER BY path LIMIT ?").bind(pid).bind(local).bind(q).bind(limit as i64).fetch_all(pool).await?;
    let mut hits = vec![];
    for (id, path, head, revision, body) in rows {
        let Some(pos) = body.to_ascii_lowercase().find(&q.to_ascii_lowercase()) else {
            continue;
        };
        let line = body[..pos].matches('\n').count() + 1;
        let start = body[..pos]
            .char_indices()
            .rev()
            .take(240)
            .last()
            .map_or(pos, |x| x.0);
        let text: String = body[start..].chars().take(900).collect();
        hits.push(SearchHit {
            source_id: id,
            source_revision: revision,
            chunk_id: format!("{head}:{line}"),
            span_start: start,
            span_end: start + text.len(),
            heading_path: format!("{path} · L{line} · {head}"),
            text,
        });
    }
    Ok(hits)
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Claim {
    statement: String,
    evidence: Vec<Citation>,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Citation {
    source_id: String,
    revision: i64,
    quote: String,
    relation: String,
}

/// The model proposes a claim. Only the host supplies locators and revision metadata.
pub(crate) async fn propose(pool: &SqlitePool, pid: &str, params: &Value) -> Result<Value> {
    let run = super::work_thread::active_run()?;
    let claim: Claim = serde_json::from_value(params.clone())?;
    let statement = claim.statement.trim();
    let fail = || AipError::Usage("请核对判断、来源授权、版本及唯一原文".into());
    if statement.is_empty()
        || statement.chars().count() > 1000
        || !(1..=6).contains(&claim.evidence.len())
    {
        return Err(fail());
    }
    let mut tx = pool.begin().await?;
    let cid:String=sqlx::query_scalar("SELECT r.conversation_id FROM runs r JOIN conversations c USING(conversation_id) WHERE r.run_id=? AND r.person_id=? AND c.person_id=r.person_id AND c.status='active'").bind(&run).bind(pid).fetch_optional(&mut *tx).await?.ok_or_else(fail)?;
    let mut evidence = vec![];
    for item in claim.evidence {
        if !matches!(item.relation.as_str(), "supports" | "contradicts")
            || item.quote.trim().is_empty()
        {
            return Err(fail());
        }
        let (path,head,body,digest):(String,String,String,String)=sqlx::query_as("SELECT path,head,body,digest FROM learning_sources WHERE person_id=? AND id=? AND revision=? AND share=1").bind(pid).bind(&item.source_id).bind(item.revision).fetch_optional(&mut *tx).await?.ok_or_else(fail)?;
        if ids::sha256_hex(body.as_bytes()) != digest {
            return Err(fail());
        }
        let anchor = super::work_thread::review_anchor(&body, Some(&item.quote))?;
        evidence.push(serde_json::json!({"source_id":item.source_id,"revision":item.revision,"path":path,"commit":head,"digest":digest,"anchor":anchor,"relation":item.relation}));
    }
    let raw = serde_json::to_string(&evidence)?;
    let id = ids::new_id();
    sqlx::query("INSERT INTO source_claims VALUES(?,?,?,?,?,?,?) ON CONFLICT(person_id,conversation_id,statement,evidence) DO NOTHING").bind(id).bind(pid).bind(cid).bind(run).bind(statement).bind(raw).bind(ids::now_iso()).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(
        serde_json::json!({"status":"pending","note":"原文位置已核对，判断仍待复核，不得宣称已经证实。"}),
    )
}

pub async fn claims(pool: &SqlitePool, pid: &str) -> Result<Vec<Value>> {
    let rows:Vec<String>=sqlx::query_scalar("SELECT json_object('id',id,'conversation',conversation_id,'statement',statement,'evidence',json(evidence),'stale',EXISTS(SELECT 1 FROM json_each(source_claims.evidence) j LEFT JOIN learning_sources s ON s.id=json_extract(j.value,'$.source_id') AND s.person_id=source_claims.person_id WHERE s.id IS NULL OR s.revision<>json_extract(j.value,'$.revision') OR s.digest<>json_extract(j.value,'$.digest'))) FROM source_claims WHERE person_id=? ORDER BY created_at DESC LIMIT 50").bind(pid).fetch_all(pool).await?;
    rows.iter().map(|s| Ok(serde_json::from_str(s)?)).collect()
}

/// One bounded evidence search. Only the progress summary is exposed in the work timeline.
pub(crate) async fn investigate(pool: &SqlitePool, pid: &str, params: &Value) -> Result<Value> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Plan {
        question: String,
        queries: Vec<String>,
    }
    let plan: Plan = serde_json::from_value(params.clone())?;
    let question = plan.question.trim();
    let mut unique = std::collections::HashSet::new();
    let terms: Vec<_> = plan.queries.iter().map(|q| q.trim()).collect();
    if !(1..=300).contains(&question.chars().count())
        || !(1..=3).contains(&terms.len())
        || terms.iter().any(|q| {
            !(1..=100).contains(&q.chars().count())
                || q.contains('"')
                || !unique.insert(q.to_lowercase())
        })
    {
        return Err(AipError::Usage(
            "请提供待查问题和 1 至 3 个不同的检索词".into(),
        ));
    }
    let mut steps = Vec::new();
    let mut excerpts = Vec::new();
    for term in terms {
        let hits = super::document::search(pool, pid, term, 2).await?;
        steps.push(serde_json::json!({"query":term,"hits":hits.len()}));
        for hit in hits {
            excerpts.push(serde_json::json!({"query":term,"source_id":hit.source_id,"source_revision":hit.source_revision,
                "chunk_id":hit.chunk_id,"text":hit.text.chars().take(600).collect::<String>()}));
        }
    }
    Ok(serde_json::json!({"progress":{"question":question,"steps":steps},"excerpts":excerpts}))
}
