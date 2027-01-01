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
