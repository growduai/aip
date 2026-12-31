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

pub async fn render(
    pool: &SqlitePool,
    root: &Path,
    pid: &str,
    tid: &str,
    sha: &str,
    confirmed: &str,
    allow_remote: bool,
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
