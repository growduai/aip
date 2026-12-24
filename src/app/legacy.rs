//! Read-only v0.1 evidence import. Keep branch histories separate from live approvals.
use crate::{
    error::{AipError, Result},
    ids,
};
use serde_json::{json, Value};
use sqlx::SqlitePool;
use std::{fs, path::Path};

fn invalid() -> AipError {
    AipError::Conflict("旧进度、运行记录或审核证据不一致".into())
}
fn field<'a>(v: &'a Value, key: &str) -> Result<&'a str> {
    v[key]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(invalid)
}

fn read(dir: &Path, name: &str) -> Result<Vec<u8>> {
    if !super::capability::safe_relative(name) {
        return Err(invalid());
    }
    let path = dir.join(name).canonicalize()?;
    if !path.starts_with(dir) || !path.is_file() {
        return Err(invalid());
    }
    Ok(fs::read(path)?)
}

fn run_evidence(base: &Path, id: &str, event: &Value, cid: &str) -> Result<Value> {
    if !super::capability::safe_relative(id) || Path::new(id).components().count() != 1 {
        return Err(invalid());
    }
    let dir = base.join(id).canonicalize()?;
    if !dir.starts_with(base) || dir.file_name() != Some(std::ffi::OsStr::new(id)) {
        return Err(invalid());
    }
    let mut files = json!({});
    for name in ["manifest.json", "run.json", "product-reviews.json"] {
        let bytes = read(&dir, name)?;
        files[name] = json!({"sha256":ids::sha256_hex(&bytes),"content":String::from_utf8(bytes).map_err(|_|invalid())?});
    }
    let parse = |name: &str| -> Result<Value> {
        Ok(serde_json::from_str(field(&files[name], "content")?)?)
    };
    let m = parse("manifest.json")?;
    let run = parse("run.json")?;
    let reviews = parse("product-reviews.json")?;
    let task = &m["task"];
    if !matches!(m["schema_version"].as_u64(), Some(1 | 2))
        || m["run_id"] != id
        || run["run_id"] != id
        || m["status"] != "local_preview"
        || run["status"] != "local_preview"
        || task["collection"] != cid
        || task["document"] != event["after"]
        || event["revision"] != files["manifest.json"]["sha256"]
    {
        return Err(invalid());
    }
    let video = task["include_video"].as_bool().ok_or_else(invalid)?;
    let checks = m["checksums"].as_object().ok_or_else(invalid)?;
    if !checks.contains_key("catalog.json")
        || m["stages"]
            .as_array()
            .ok_or_else(invalid)?
            .iter()
            .any(|v| v == "video")
            != video
    {
        return Err(invalid());
    }
    for product in if video {
        &["article", "video"][..]
    } else {
        &["article"][..]
    } {
        let path = field(&m, product)?;
        if !checks.contains_key(path) {
            return Err(invalid());
        }
        let last = reviews
            .as_array()
            .ok_or_else(invalid)?
            .iter()
            .rev()
            .find(|v| v["revision"] == event["revision"] && v["product"] == *product)
            .ok_or_else(invalid)?;
        field(last, "reviewer")?;
        if last["decision"] != "approved" {
            return Err(invalid());
        }
    }
    for (path, expected) in checks {
        if expected != &ids::sha256_hex(&read(&dir, path)?) {
            return Err(invalid());
        }
    }
    Ok(
        json!({"scope":[field(&m,"user")?,field(&m,"instance")?,field(task,"variant")?,video],"files":files}),
    )
}

pub async fn import(
    pool: &SqlitePool,
    person: &str,
    progress: &Path,
    runs: &Path,
    queue: &Path,
    apply: bool,
) -> Result<Value> {
    let rows: Value = serde_json::from_slice(&fs::read(queue)?)?;
    let sequence = super::sequence::Queue::parse(&rows)?;
    let cid = field(&rows[0], "collection")?;
    let source = fs::read_to_string(progress)?;
    let state: Value = serde_json::from_str(&source)?;
    let history = state["history"].as_array().ok_or_else(invalid)?;
    let base = runs.canonicalize()?;
    let mut stack = Vec::new();
    let mut records = json!({});
    let mut scope = Value::Null;
    let mut cursor = history
        .first()
        .map(|v| &v["before"])
        .unwrap_or(&state["after"]);
    for event in history {
        let id = field(event, "run_id")?;
        if event.get("before") != Some(cursor) || event.get("after").is_none() {
            return Err(invalid());
        }
        match field(event, "action")? {
            "advance" => {
                field(event, "after")?;
                let evidence = run_evidence(&base, id, event, cid)?;
                if !scope.is_null() && scope != evidence["scope"] {
                    return Err(invalid());
                }
                scope = evidence["scope"].clone();
                records[id] = evidence;
                stack.push((id, cursor));
            }
            "rollback" => {
                if stack.pop() != Some((id, &event["after"])) {
                    return Err(invalid());
                }
            }
            _ => return Err(invalid()),
        }
        cursor = &event["after"];
    }
    if state.get("after") != Some(cursor) {
        return Err(invalid());
    }
    let position = if cursor.is_null() {
        0
    } else {
        rows.as_array()
            .ok_or_else(invalid)?
            .iter()
            .position(|v| v["id"] == *cursor)
            .ok_or_else(invalid)?
            + 1
    };
    let old = &rows[position]["id"];
    let live = sequence
        .next(pool, person)
        .await?
        .map(|v| v["id"].clone())
        .unwrap_or(Value::Null);
    let evidence =
        json!({"person_id":person,"collection":cid,"progress":source,"runs":records,"queue":rows});
    let raw = serde_json::to_string(&evidence)?;
    let hash = ids::sha256_hex(raw.as_bytes());
    let mut inserted = false;
    if apply {
        inserted=sqlx::query("INSERT INTO legacy_history(snapshot_sha256,person_id,collection_id,evidence_json,imported_at) VALUES(?,?,?,?,?) ON CONFLICT(snapshot_sha256) DO NOTHING")
            .bind(&hash).bind(person).bind(cid).bind(raw).bind(ids::now_iso()).execute(pool).await?.rows_affected()==1;
    }
    Ok(
        json!({"snapshot_sha256":hash,"inserted":inserted,"scope":scope,"events":history.len(),"legacy_next":old,"current_next":live,"matches":*old==live,"live_progress_changed":false}),
    )
}
