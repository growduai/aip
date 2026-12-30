//! Bounded dataflow. Only completed steps may supply a verified artifact.
use super::{capability, file_task, person, task};
use crate::error::{AipError, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::SqlitePool;
use std::{collections::BTreeMap, path::Path};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Node {
    id: String,
    operation: String,
    #[serde(default)]
    providers: Vec<String>,
    #[serde(default)]
    after: Vec<String>,
    #[serde(default)]
    when: Option<String>,
    #[serde(default)]
    options: Option<Value>,
}

fn levels(nodes: &[Node]) -> Result<BTreeMap<String, usize>> {
    if !(1..=64).contains(&nodes.len()) {
        return Err(AipError::Usage("需要 1 到 64 个节点".into()));
    }
    let mut levels = BTreeMap::new();
    for n in nodes {
        if !capability::valid_identifier(&n.id) || levels.contains_key(&n.id) {
            return Err(AipError::Usage(format!("无效或重复的节点 {}", n.id)));
        }
        let mut level = 0;
        for input in &n.after {
            let parent = levels
                .get(input)
                .ok_or_else(|| AipError::Usage(format!("请按依赖顺序列出节点，缺少 {input}")))?;
            level = level.max(parent + 1);
        }
        levels.insert(n.id.clone(), level);
    }
    Ok(levels)
}

pub async fn run(
    pool: &SqlitePool,
    root: &Path,
    person: &str,
    plan: &Path,
    source: &Path,
) -> Result<Value> {
    let nodes: Vec<Node> = serde_json::from_slice(&std::fs::read(plan)?)?;
    let levels = levels(&nodes)?;
    let pid = person::resolve(pool, person).await?.person_id;
    let usable = capability::usable(pool, Some(&pid)).await?;
    let mut selected = BTreeMap::new();
    for n in &nodes {
        let ids: Vec<_> = usable
            .iter()
            .filter(|c| {
                c.manifest
                    .operation_specs
                    .get(&n.operation)
                    .is_some_and(|s| s.external != "publish" && !s.account)
            })
            .map(|c| c.manifest.id.clone())
            .collect();
        let id = if n.providers.is_empty() && ids.len() == 1 {
            ids.first()
        } else {
            n.providers.iter().find(|id| ids.contains(*id))
        };
        selected.insert(
            n.id.clone(),
            id.ok_or_else(|| AipError::Usage(format!("请为 {} 指定可用本地提供者", n.id)))?
                .clone(),
        );
    }
    let mut report = BTreeMap::<String, Value>::new();
    let mut outputs = BTreeMap::<String, (std::path::PathBuf, String, String)>::new();
    for level in 0..=*levels.values().max().unwrap() {
        let batch: Vec<_> = nodes.iter().filter(|n| levels[&n.id] == level).collect();
        for group in batch.chunks(4) {
            let mut jobs = Vec::new();
            for &n in group {
                if n.after.iter().any(|k| !outputs.contains_key(k)) {
                    report.insert(n.id.clone(), json!({"state":"Blocked"}));
                    continue;
                }
                let inputs: Vec<(std::path::PathBuf, String, String)> = if n.after.is_empty() {
                    vec![(
                        source.to_owned(),
                        "document".into(),
                        capability::digest_file(source)?,
                    )]
                } else {
                    n.after.iter().map(|k| outputs[k].clone()).collect()
                };
                if n.when
                    .as_ref()
                    .is_some_and(|kind| !inputs.iter().any(|i| &i.1 == kind))
                {
                    report.insert(n.id.clone(), json!({"state":"Skipped"}));
                    continue;
                }
                let provider = &selected[&n.id];
                let pid = &pid;
                jobs.push(async move {
                    let files = inputs
                        .iter()
                        .enumerate()
                        .map(|(i, (path, kind, sha))| {
                            if capability::digest_file(path)? != *sha {
                                return Err(AipError::Conflict("上游文件已变化".into()));
                            }
                            let ext = path.extension().and_then(|v| v.to_str()).unwrap_or("bin");
                            Ok((format!("in/input-{i}.{ext}"), path.as_path(), kind.as_str()))
                        })
                        .collect::<Result<Vec<_>>>()?;
                    let (tid, state) = file_task::execute(
                        pool,
                        root,
                        pid,
                        provider,
                        &n.operation,
                        n.options.clone().unwrap_or(json!({})),
                        &files,
                        false,
                    )
                    .await?;
                    Ok::<_, AipError>((n, tid, state))
                });
            }
            for result in futures_util::future::join_all(jobs).await {
                let (n, tid, state) = result?;
                report.insert(
                    n.id.clone(),
                    json!({"task_id":tid,"state":state,"provider":selected[&n.id]}),
                );
                if state == "Completed" {
                    let info = task::show(pool, &tid).await?;
                    let step = &info.steps[0];
                    let artifact = &step.output_refs["artifacts"][0];
                    if let (Some(rel), Some(kind), Some(sha)) = (
                        artifact["path"].as_str(),
                        artifact["kind"].as_str(),
                        artifact["sha256"].as_str(),
                    ) {
                        outputs.insert(
                            n.id.clone(),
                            (
                                task::artifact_path(root, &tid, &step.step_id, rel)?,
                                kind.to_string(),
                                sha.to_string(),
                            ),
                        );
                    }
                }
            }
        }
    }
    Ok(json!(report))
}
