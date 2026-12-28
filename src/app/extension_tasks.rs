//! Chat may discover and propose. Only a user task action starts the process.
use super::{
    capability::{self, InstalledCapability},
    capability_deps,
    task::{self, StepSpec},
};
use crate::error::{AipError, Result};
use serde_json::{json, Value};
use sqlx::SqlitePool;

fn pin(c: &InstalledCapability) -> Result<Value> {
    Ok(
        json!({"manifest":capability::manifest_sha256(c)?,"entry":capability::digest_file(&c.entry_path)?}),
    )
}

pub(super) fn verify(c: &InstalledCapability, op: &str, expected: &Value) -> Result<()> {
    if !c.manifest.chat_operations.contains_key(op) || &pin(c)? != expected {
        return Err(AipError::Conflict(
            "提案对应的能力已变化，请重新提案".into(),
        ));
    }
    Ok(())
}

pub(crate) async fn discover(pool: &SqlitePool, pid: &str) -> Result<Value> {
    let mut items = Vec::new();
    for row in capability::person_report(pool, pid)
        .await?
        .into_iter()
        .filter(|c| c.external && c.ready)
    {
        let c = capability_deps::installed(pool, &row.id).await?;
        if capability::ensure_authorized(pool, &c).await.is_err() {
            continue;
        }
        for (op, description) in c.manifest.chat_operations {
            items.push(json!({"capability":row.id,"operation":op,"description":description}))
        }
    }
    Ok(json!({"operations":items}))
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Proposal {
    capability: String,
    operation: String,
    text: String,
}

pub(crate) async fn propose(pool: &SqlitePool, pid: &str, params: &Value) -> Result<Value> {
    let Proposal {
        capability: id,
        operation,
        text,
    } = serde_json::from_value(params.clone())
        .map_err(|_| AipError::Usage("提案仅接受 capability、operation 和 text".into()))?;
    if text.trim().is_empty() || text.len() > 16384 {
        return Err(AipError::Usage("提案文本须为 1 到 16384 字节".into()));
    }
    capability::ensure_person_loaded(pool, pid, &id).await?;
    let c = capability_deps::installed(pool, &id).await?;
    capability::ensure_authorized(pool, &c).await?;
    if !c.manifest.chat_operations.contains_key(&operation) {
        return Err(AipError::PolicyDenied("此操作未开放对话提案".into()));
    }
    let title = format!("待确认扩展 · {id} / {operation}");
    let goal = format!(
        "能力 {id} {}\n操作 {operation}\n声明权限 {}\n输入文本 {}",
        c.manifest.version,
        c.manifest.permissions.join("、"),
        json!(text)
    );
    let request = json!({"operation":operation,"inputs":[],"output_dir":"out","options":{"text":text},"_proposal_pin":pin(&c)?});
    let steps = [
        StepSpec {
            kind: "tool".into(),
            name: Some(id),
            content: Some(request.to_string()),
        },
        StepSpec {
            kind: "review".into(),
            name: None,
            content: None,
        },
        StepSpec {
            kind: "deliver".into(),
            name: None,
            content: None,
        },
    ];
    let tid = task::create(pool, pid, &title, &goal, &steps).await?;
    Ok(
        json!({"task_id":tid,"state":"Planned","note":"仅创建提案，尚未运行。请用户在任务详情核对并确认执行，产物需另行审核。"}),
    )
}
