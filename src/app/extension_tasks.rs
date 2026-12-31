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
            items.push(json!({"capability":row.id,"operation":op,"description":description,"input":"text"}))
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
    create_proposal(pool, root, pid, params, None).await
}
async fn create_proposal(
    pool: &SqlitePool,
    root: &std::path::Path,
    pid: &str,
    params: &Value,
    base: Option<(&str, &str, &Value)>,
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
    let title = if let Some((_, path, expected)) = base {
        if !document || &pin(&c)? != expected {
            return Err(AipError::Conflict("能力版本变化，请重新核对".into()));
        }
        format!("修订 · {id} · {path}")
    } else {
        format!("待确认扩展 · {id} / {operation}")
    };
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
        if let Some((parent, _, _)) = base {
            let changed=sqlx::query("UPDATE conversation_work SET parent_task=? WHERE task_id=? AND conversation_id=(SELECT conversation_id FROM conversation_work WHERE task_id=?)").bind(parent).bind(&tid).bind(parent).execute(&mut *unit.tx).await?;
            if changed.rows_affected() != 1 {
                return Err(AipError::Conflict("来源会话已变化".into()));
            }
        }
        unit.commit().await?;
        tid
    } else {
        task::create(pool, pid, &title, &goal, &steps).await?
    };
    Ok(
        json!({"task_id":tid,"state":"Planned","note":"仅创建提案，尚未运行。请用户在任务详情核对并确认执行，产物需另行审核。"}),
    )
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
#[serde(untagged)]
enum Edit {
    Single {
        task_id: String,
        path: String,
        value: Value,
    },
    Batch {
        task_id: String,
        changes: Vec<Change>,
    },
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    path: String,
    value: Value,
}

fn replace(doc: &mut Value, path: &str, value: Value) -> Result<()> {
    let field = doc
        .pointer_mut(path)
        .ok_or_else(|| AipError::Usage("字段不存在".into()))?;
    if !(field.is_string() && value.is_string()
        || field.is_boolean() && value.is_boolean()
        || field.is_number() && value.is_number())
        || *field == value
    {
        return Err(AipError::Usage(
            "仅可替换不同值的同类型单个文本、数字或布尔字段".into(),
        ));
    }
    *field = value;
    Ok(())
}

fn edited(mut doc: Value, changes: Vec<Change>) -> Result<(Value, Vec<String>)> {
    if !(1..=16).contains(&changes.len()) {
        return Err(AipError::Usage("每次修订限 1 至 16 个字段".into()));
    }
    let mut paths = Vec::new();
    for Change { path, value } in changes {
        if paths.contains(&path) {
            return Err(AipError::Usage("修订路径重复".into()));
        }
        replace(&mut doc, &path, value)?;
        paths.push(path);
    }
    Ok((doc, paths))
}

pub(crate) async fn revise(
    pool: &SqlitePool,
    root: &std::path::Path,
    pid: &str,
    params: &Value,
) -> Result<Value> {
    let (task_id, changes) = match serde_json::from_value::<Edit>(params.clone())? {
        Edit::Single {
            task_id,
            path,
            value,
        } => (task_id, vec![Change { path, value }]),
        Edit::Batch { task_id, changes } => (task_id, changes),
    };
    let run = super::work_thread::active_run()?;
    let invalid = || AipError::PolicyDenied("无法验证本会话原始提案或输入摘要".into());
    let (step, raw): (String, String) = sqlx::query_as(
        "SELECT s.step_id,s.input_refs FROM task_steps s JOIN tasks t USING(task_id)
         JOIN conversation_work w USING(task_id) JOIN runs r USING(conversation_id)
         WHERE r.run_id=? AND r.person_id=? AND t.person_id=r.person_id AND t.task_id=?
         AND t.state IN ('Planned','ReviewRequired','Completed') AND s.ordinal=0 AND s.kind='tool'",
    )
    .bind(run)
    .bind(pid)
    .bind(&task_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(invalid)?;
    let spec: StepSpec = serde_json::from_str(&raw)?;
    let id = spec.name.ok_or_else(invalid)?;
    let req: Value = serde_json::from_str(&spec.content.ok_or_else(invalid)?)?;
    let input = &req["inputs"][0];
    if input["path"] != "in/proposal.json" || req["_proposal_pin"].is_null() {
        return Err(invalid());
    }
    let file =
        task::artifact_path(root, &task_id, &step, "in/proposal.json").map_err(|_| invalid())?;
    let bytes = std::fs::read(file).map_err(|_| invalid())?;
    if input["sha256"] != crate::ids::sha256_hex(&bytes) {
        return Err(invalid());
    }
    let (doc, paths) = edited(serde_json::from_slice(&bytes)?, changes)?;
    let path = if paths.len() == 1 {
        paths[0].clone()
    } else {
        format!("{} 个字段", paths.len())
    };
    let args = json!({"capability":id,"operation":req["operation"],"text":doc.to_string()});
    let mut result = create_proposal(
        pool,
        root,
        pid,
        &args,
        Some((&task_id, &path, &req["_proposal_pin"])),
    )
    .await?;
    result["parent"] = json!(task_id);
    result["changed"] = if paths.len() == 1 {
        json!(path)
    } else {
        json!(paths)
    };
    Ok(result)
}

#[test]
fn revision_preserves_siblings() {
    let mut doc = json!({"items":[{"text":"a","n":1}],"keep":true});
    for p in ["", "/missing", "/items/0", "/items/0/n"] {
        assert!(replace(&mut doc, p, json!("b")).is_err());
    }
    replace(&mut doc, "/items/0/text", json!("b")).unwrap();
    assert_eq!(doc, json!({"items":[{"text":"b","n":1}],"keep":true}));
}

#[test]
fn batch_revision_checks_every_change_before_proposal() {
    let base = json!({"a":"old","b":[0,true]});
    let change = |path: &str, value: Value| Change {
        path: path.into(),
        value,
    };
    let first = || change("/a", json!("new"));
    let (doc, paths) = edited(base.clone(), vec![first(), change("/b/0", json!(1))]).unwrap();
    assert_eq!(doc, json!({"a":"new","b":[1,true]}));
    assert_eq!(paths, ["/a", "/b/0"]);
    for second in [
        change("/a", json!("other")),
        change("/b/1", json!(0)),
        change("/bad", json!(1)),
    ] {
        assert!(edited(base.clone(), vec![first(), second]).is_err());
    }
    assert!(edited(base, vec![]).is_err());
    assert!(serde_json::from_value::<Edit>(
        json!({"task_id":"x","path":"/a","value":"new","changes":[]})
    )
    .is_err());
}
