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
    let document = c
        .manifest
        .operation_specs
        .get(op)
        .is_some_and(|spec| spec.chat_document.is_some());
    if (!document && !c.manifest.chat_operations.contains_key(op)) || &pin(c)? != expected {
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
        for (op, spec) in &c.manifest.operation_specs {
            if let Some(description) = &spec.chat_document {
                items.push(json!({"capability":row.id,"operation":op,"description":description,"input":"json_document","review":spec.review_artifact}));
            }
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

pub(crate) async fn propose(
    pool: &SqlitePool,
    root: &std::path::Path,
    pid: &str,
    params: &Value,
) -> Result<Value> {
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
    let document = c
        .manifest
        .operation_specs
        .get(&operation)
        .is_some_and(|s| s.chat_document.is_some());
    if !document && !c.manifest.chat_operations.contains_key(&operation) {
        return Err(AipError::PolicyDenied("此操作未开放对话提案".into()));
    }
    let title = format!("待确认扩展 · {id} / {operation}");
    let goal = format!(
        "能力 {id} {}\n操作 {operation}\n声明权限 {}\n输入文本 {}",
        c.manifest.version,
        c.manifest.permissions.join("、"),
        json!(text)
    );
    let mut request = json!({"operation":operation,"inputs":[],"output_dir":"out","options":{},"_proposal_pin":pin(&c)?});
    if document {
        if !serde_json::from_str::<Value>(&text).is_ok_and(|v| v.is_object()) {
            return Err(AipError::Usage(
                "此操作需要一份 JSON 对象，请按能力说明重新生成。".into(),
            ));
        }
        request["inputs"] = json!([{"kind":"document","path":"in/proposal.json","sha256":crate::ids::sha256_hex(text.as_bytes())}]);
    } else {
        request["options"] = json!({"text":text});
    }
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
    let tid = if document {
        let source = tempfile::NamedTempFile::new()?;
        std::fs::write(source.path(), text)?;
        let (tid, tx) = task::begin_task(pool, pid, &title, &goal, &steps, json!({})).await?;
        let mut unit = super::unit::Unit::stage(root, &tid, tx)?;
        let step: String =
            sqlx::query_scalar("SELECT step_id FROM task_steps WHERE task_id=? AND ordinal=0")
                .bind(&tid)
                .fetch_one(&mut *unit.tx)
                .await?;
        task::stage_input(
            &mut unit.tx,
            root,
            &tid,
            &step,
            "in/proposal.json",
            source.path(),
        )
        .await?;
        unit.commit().await?;
        tid
    } else {
        task::create(pool, pid, &title, &goal, &steps).await?
    };
    Ok(
        json!({"task_id":tid,"state":"Planned","note":"仅创建提案，尚未运行。请用户在任务详情核对并确认执行，产物需另行审核。"}),
    )
}
