//! 已登记的本地文件操作。外部写入必须走专用确认流程。
use super::{capability, operations, task};
use crate::error::{AipError, Result};
use serde_json::{json, Value};
use std::path::Path;

fn validate(kinds: &[String], files: &[(String, &Path, &str)]) -> Result<()> {
    let mut names = std::collections::BTreeSet::new();
    for (name, path, _) in files {
        if !name.starts_with("in/")
            || !capability::safe_relative(name)
            || !names.insert(name)
            || !path.is_file()
        {
            return Err(AipError::Usage(format!("无效或重复的暂存输入：{name}")));
        }
    }
    if kinds.is_empty() {
        return Ok(());
    }
    let mut cursor = 0;
    for kind in kinds {
        if let Some(repeat) = kind.strip_prefix('*') {
            while files
                .get(cursor)
                .is_some_and(|f| repeat.is_empty() || f.2 == repeat)
            {
                cursor += 1;
            }
        } else if files.get(cursor).is_some_and(|f| f.2 == kind) {
            cursor += 1;
        } else {
            return Err(AipError::Usage(format!("缺少声明的输入：{kind}")));
        }
    }
    if cursor != files.len() {
        return Err(AipError::Usage("输入类型与能力清单不符".into()));
    }
    Ok(())
}

pub async fn run(
    pool: &sqlx::SqlitePool,
    root: &Path,
    person: &str,
    operation: &str,
    options: Value,
    files: &[(String, &Path, &str)],
    require_review: bool,
) -> Result<(String, String)> {
    let pid = super::person::resolve(pool, person).await?.person_id;
    let (id, _) = capability::require_provider(pool, Some(&pid), operation).await?;
    execute(
        pool,
        root,
        &pid,
        &id,
        operation,
        options,
        files,
        require_review,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn execute(
    pool: &sqlx::SqlitePool,
    root: &Path,
    pid: &str,
    id: &str,
    operation: &str,
    options: Value,
    files: &[(String, &Path, &str)],
    require_review: bool,
) -> Result<(String, String)> {
    let (tid, tx) = prepare(
        pool,
        root,
        pid,
        id,
        operation,
        options,
        files,
        require_review,
    )
    .await?;
    tx.commit().await?;
    let state = task::run(pool, root, &tid).await?;
    Ok((tid, state))
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn prepare(
    pool: &sqlx::SqlitePool,
    root: &Path,
    pid: &str,
    id: &str,
    operation: &str,
    options: Value,
    files: &[(String, &Path, &str)],
    require_review: bool,
) -> Result<(String, super::unit::Unit)> {
    let spec = operations::spec(pool, id, operation)
        .await?
        .ok_or_else(|| AipError::Usage(format!("未声明操作 {operation}")))?;
    if spec.external == "publish" || spec.account {
        return Err(AipError::PolicyDenied(
            "此入口只允许无需账号的本地操作".into(),
        ));
    }
    if let Some(message) =
        operations::platform_error(&spec, options["platform"].as_str().unwrap_or_default())
    {
        return Err(AipError::PolicyDenied(message));
    }
    validate(&spec.input_kinds, files)?;
    let mut inputs = Vec::new();
    for (name, path, kind) in files {
        let digest = crate::ids::sha256_hex(&std::fs::read(path)?);
        inputs.push(json!({"kind":kind,"path":name,"sha256":digest}));
    }
    let request = json!({"protocol":1,"capability":id,"operation":operation,"inputs":inputs,"options":options,"output_dir":"out"});
    let steps = super::operations::task_steps(&spec, &request, require_review);
    let title = options["title"].as_str().unwrap_or(&spec.title);
    let (tid, tx) =
        task::begin_task(pool, pid, title, &spec.title, &steps, serde_json::json!({})).await?;
    let mut unit = super::unit::Unit::stage(root, &tid, tx)?;
    let tx = &mut unit.tx;
    let step: String =
        sqlx::query_scalar("SELECT step_id FROM task_steps WHERE task_id=? AND ordinal=0")
            .bind(&tid)
            .fetch_one(&mut **tx)
            .await?;
    for (name, path, _) in files {
        task::stage_input(tx, root, &tid, &step, name, path).await?;
    }
    Ok((tid, unit))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn required_repeated_and_duplicate_inputs() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("test");
        std::fs::write(&f, "test").unwrap();
        let kinds = ["text".to_owned(), "*attachment".to_owned()];
        let mut inputs = vec![("in/a".into(), f.as_path(), "text")];
        assert!(validate(&kinds, &[]).is_err());
        validate(&kinds, &inputs).unwrap();
        inputs.push(("in/b".into(), f.as_path(), "attachment"));
        validate(&kinds, &inputs).unwrap();
        inputs.push(inputs[1].clone());
        assert!(validate(&kinds, &inputs).is_err());
    }
}

/// Stage a person's current revision as an immutable input to a reviewed local operation.
pub async fn from_revision(
    pool: &sqlx::SqlitePool,
    root: &Path,
    person: &str,
    document: &str,
    revision: i64,
    operation: &str,
    mut options: Value,
) -> Result<(String, String)> {
    capability::ensure_person_loaded(pool, person, "aip.document").await?;
    let source = super::document::doc_list(pool, person)
        .await?
        .into_iter()
        .find(|d| d.document_id == document && d.current_revision == revision)
        .ok_or_else(|| AipError::Usage("文档不可用或版本已变化，请刷新。".into()))?;
    let text = super::document::revision_text(pool, root, person, document, revision).await?;
    let title = text
        .lines()
        .find_map(|s| s.strip_prefix("# "))
        .unwrap_or(&source.rel_path);
    options["title"] = json!(format!(
        "{} · v{}",
        title.chars().take(80).collect::<String>(),
        revision
    ));
    options["source"] = json!({"id":document,"revision":revision});
    let dir = tempfile::tempdir()?;
    let digest = crate::ids::sha256_hex(text.as_bytes());
    let mut inputs = vec![(
        "in/article.md".to_string(),
        dir.path().join("article.md"),
        "document",
    )];
    std::fs::write(&inputs[0].1, text)?;
    if operation == "lesson.render" {
        let commit:Option<String>=sqlx::query_scalar("SELECT b.head_commit_id FROM branches b JOIN people p ON p.person_id=b.person_id AND p.current_branch=b.name WHERE p.person_id=?").bind(person).fetch_one(pool).await?;
        let profile =
            super::identity::stage(pool, root, person, commit.as_deref(), dir.path(), true)
                .await?
                .ok_or_else(|| AipError::Usage("请先在人物素材中保存完整身份".into()))?;
        let assets = super::asset::list(pool, person).await?;
        let key = format!("lesson.v1/{digest}");
        let mut links = assets.iter().filter(|a| a.notes.as_deref() == Some(&key));
        let link = links
            .next()
            .ok_or_else(|| AipError::Usage("当前母稿版本没有关联的已审配音和视频".into()))?;
        let index: Value = serde_json::from_slice(
            &crate::adapters::objects::read_object(root, &link.content_hash).await?,
        )?;
        if links.next().is_some()
            || index["source"] != digest
            || index["voice"] != profile["settings"]
            || index["brand"] != profile["brand"]
            || index["assets"] != profile["assets"]
        {
            return Err(AipError::Usage(
                "原片与当前人物版本不一致或存在多份关联，请重新核对。".into(),
            ));
        }
        options["identity"] =
            json!({"commit":commit,"brand":profile["brand"],"settings":profile["settings"]});
        for role in ["portrait", "logo", "intro", "outro"] {
            let name = format!("identity-{role}");
            inputs.push((format!("in/{name}"), dir.path().join(name), role));
        }
        for (name, kind) in [
            ("original.mp4", "video"),
            ("narration.mp3", "voice"),
            ("storyboard.json", "other"),
            ("spoken.txt", "other"),
        ] {
            let item = assets
                .iter()
                .find(|a| a.kind == kind && index["files"][name] == a.content_hash)
                .ok_or_else(|| AipError::Usage(format!("当前人物缺少已登记的 {name}")))?;
            let path = dir.path().join(name);
            std::fs::write(
                &path,
                crate::adapters::objects::read_object(root, &item.content_hash).await?,
            )?;
            inputs.push((format!("in/{name}"), path, kind));
        }
    }
    let staged = inputs
        .iter()
        .map(|(name, path, kind)| (name.clone(), path.as_path(), *kind))
        .collect::<Vec<_>>();
    run(pool, root, person, operation, options, &staged, true).await
}
