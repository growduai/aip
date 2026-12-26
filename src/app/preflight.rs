//! v0.1.0 工作区只读迁移预检（M1）。
//! 只读取旧 TOML、身份 JSON、任务/进度文件和新工作区 SQLite；
//! 不写原目录、不复制内容、不自动改写绑定，也不代替人工迁移决策。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{Map, Value};
use sqlx::{sqlite::SqliteConnectOptions, SqlitePool};
use std::time::Duration;

use crate::config::WorkspaceConfig;
use crate::core::workspace as ws;
use crate::error::Result;

const TOP_LEVEL_KEYS: &[&str] = &[
    "collection",
    "series",
    "document",
    "source_id",
    "variant",
    "include_video",
];

const GROUP_KEYS: &[(&str, &[&str])] = &[
    ("digital_person", &["cli"]),
    ("repos", &["aip", "aik", "aim", "aid", "aiv", "aiu"]),
    (
        "content",
        &["id", "root", "docs", "knowledge", "adapter", "site_base"],
    ),
    ("user", &["identity"]),
    ("outputs", &["root"]),
    ("dependencies", &["node", "python"]),
    ("workflow", &["task", "progress", "reviews", "episodes"]),
    ("fonts", &["candidates"]),
];

const PATH_KEYS: &[(&str, &[&str])] = &[
    ("digital_person", &["cli"]),
    ("repos", &["aip", "aik", "aim", "aid", "aiv", "aiu"]),
    ("content", &["root", "docs", "knowledge"]),
    ("user", &["identity"]),
    ("outputs", &["root"]),
    ("dependencies", &["node", "python"]),
    ("workflow", &["task", "progress", "reviews", "episodes"]),
];

#[derive(Debug, Clone, Serialize)]
pub struct PreflightCheck {
    pub name: String,
    pub ok: bool,
    pub detail: Value,
}

#[derive(Debug, Serialize)]
pub struct TaskSummary {
    pub task_id: String,
    pub state: String,
    pub title: String,
}

#[derive(Debug, Serialize)]
pub struct PreflightReport {
    pub root: String,
    pub initialized: bool,
    pub ready: bool,
    pub legacy_config: Option<String>,
    pub identity: Option<String>,
    pub checks: Vec<PreflightCheck>,
    pub legacy: Option<Value>,
    pub tasks: Vec<TaskSummary>,
}

#[derive(Debug, Default)]
struct ParsedToml {
    root: BTreeMap<String, Value>,
    groups: BTreeMap<String, BTreeMap<String, Value>>,
}

fn allowed_key(group: Option<&str>, key: &str) -> bool {
    match group {
        Some(g) => GROUP_KEYS
            .iter()
            .any(|(name, keys)| *name == g && keys.contains(&key)),
        None => TOP_LEVEL_KEYS.contains(&key),
    }
}

/// 解析 v0.1.0 TOML 配置与按合集组织的进度表。
fn parse_simple_toml(path: &Path) -> std::result::Result<ParsedToml, String> {
    let body = std::fs::read_to_string(path).map_err(|e| format!("{}: {}", path.display(), e))?;
    let parsed: toml::Value =
        toml::from_str(&body).map_err(|e| format!("{}: {}", path.display(), e))?;
    let mut out = ParsedToml::default();
    let table = parsed
        .as_table()
        .ok_or_else(|| format!("{}: TOML 根必须是表", path.display()))?;
    for (name, value) in table {
        if let Some(group) = value.as_table() {
            if !GROUP_KEYS.iter().any(|(known, _)| *known == name) {
                out.root.insert(
                    name.clone(),
                    serde_json::to_value(value).map_err(|e| e.to_string())?,
                );
                continue;
            }
            let mut values = BTreeMap::new();
            for (key, value) in group {
                if !allowed_key(Some(name), key) {
                    return Err(format!("{}: 未知配置 {}.{}", path.display(), name, key));
                }
                values.insert(
                    key.clone(),
                    serde_json::to_value(value).map_err(|e| e.to_string())?,
                );
            }
            out.groups.insert(name.clone(), values);
        } else {
            if !allowed_key(None, name) {
                return Err(format!("{}: 未知根字段 {}", path.display(), name));
            }
            out.root.insert(
                name.clone(),
                serde_json::to_value(value).map_err(|e| e.to_string())?,
            );
        }
    }
    Ok(out)
}

fn resolve_paths(config_dir: &Path, groups: &mut BTreeMap<String, BTreeMap<String, Value>>) {
    let content_root = groups
        .get("content")
        .and_then(|g| g.get("root"))
        .and_then(Value::as_str)
        .map(PathBuf::from);
    for (group, keys) in PATH_KEYS {
        let Some(values) = groups.get_mut(*group) else {
            continue;
        };
        for key in *keys {
            if let Some(Value::String(raw)) = values.get(*key) {
                let base = if *group == "content" && *key != "root" {
                    content_root
                        .clone()
                        .unwrap_or_else(|| config_dir.to_path_buf())
                } else {
                    config_dir.to_path_buf()
                };
                // 旧配置里的相对路径以配置文件所在目录为基准，而不是当前工作目录。
                let base = if base.is_absolute() {
                    base
                } else {
                    config_dir.join(base)
                };
                let resolved = base
                    .join(raw)
                    .canonicalize()
                    .unwrap_or_else(|_| base.join(raw));
                values.insert(
                    (*key).to_string(),
                    Value::String(resolved.display().to_string()),
                );
            }
        }
    }
}

fn valid_local_id(value: &str) -> bool {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
        return false;
    }
    value
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

fn valid_progress_value(value: &Value) -> bool {
    fn walk(value: &Value) -> bool {
        let Some(table) = value.as_object() else {
            return false;
        };
        if table.contains_key("after") {
            return table.keys().all(|k| k == "after")
                && table
                    .get("after")
                    .is_none_or(|v| v.is_null() || v.as_str().is_some_and(valid_local_id));
        }
        !table.is_empty() && table.values().all(walk)
    }
    walk(value)
}

fn map_value(groups: &BTreeMap<String, BTreeMap<String, Value>>) -> Value {
    let mut out = Map::new();
    for (group, values) in groups {
        let mut item = Map::new();
        for (key, value) in values {
            item.insert(key.clone(), value.clone());
        }
        out.insert(group.clone(), Value::Object(item));
    }
    Value::Object(out)
}

fn root_map_value(root: &BTreeMap<String, Value>) -> Value {
    root.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
}

fn check(name: &str, ok: bool, detail: Value) -> PreflightCheck {
    PreflightCheck {
        name: name.to_string(),
        ok,
        detail,
    }
}

pub async fn preflight(root: &Path, legacy_config: Option<&Path>) -> Result<PreflightReport> {
    let mut checks = Vec::new();
    let db = ws::db_path(root);
    let mut initialized = db.exists();
    let mut pool: Option<SqlitePool> = None;

    if db.exists() {
        let options = SqliteConnectOptions::new()
            .filename(&db)
            .read_only(true)
            .busy_timeout(Duration::from_secs(5));
        match SqlitePool::connect_with(options).await {
            Ok(read_pool) => {
                let version: i64 =
                    sqlx::query_scalar("SELECT COALESCE(MAX(version), 0) FROM _sqlx_migrations")
                        .fetch_one(&read_pool)
                        .await?;
                let people: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM people")
                    .fetch_one(&read_pool)
                    .await?;
                let missing_dirs = ws::missing_dirs(root);
                initialized = true;
                checks.push(check(
                    "target_workspace",
                    missing_dirs.is_empty(),
                    serde_json::json!({
                        "schema_version": version,
                        "people": people,
                        "missing_dirs": missing_dirs,
                    }),
                ));
                pool = Some(read_pool);
            }
            Err(e) => checks.push(check(
                "target_workspace",
                false,
                serde_json::json!({"error": e.to_string()}),
            )),
        }
    } else {
        checks.push(check(
            "target_workspace",
            false,
            serde_json::json!({"missing": db.display().to_string()}),
        ));
    }

    let config_path = root.join("config/workspace.json");
    let config_ok = match std::fs::read_to_string(&config_path) {
        Ok(body) => match serde_json::from_str::<WorkspaceConfig>(&body) {
            Ok(config) => {
                checks.push(check(
                    "workspace_config",
                    config.schema_version == crate::config::SCHEMA_VERSION,
                    serde_json::json!({
                        "path": config_path.display().to_string(),
                        "schema_version": config.schema_version,
                    }),
                ));
                true
            }
            Err(e) => {
                checks.push(check("workspace_config", false, serde_json::json!({"path": config_path.display().to_string(), "error": e.to_string()})));
                false
            }
        },
        Err(e) => {
            checks.push(check("workspace_config", false, serde_json::json!({"path": config_path.display().to_string(), "error": e.to_string()})));
            false
        }
    };

    let mut legacy_value = None;
    let mut identity_value = None;
    let mut identity_path = None;
    let mut task_path = None;
    let mut legacy_ok = true;

    if let Some(path) = legacy_config {
        let base_result = parse_simple_toml(path);
        let base = match base_result {
            Ok(v) => v,
            Err(e) => {
                legacy_ok = false;
                checks.push(check(
                    "legacy_config",
                    false,
                    serde_json::json!({"path": path.display().to_string(), "error": e}),
                ));
                return finalize(
                    root,
                    initialized,
                    config_ok,
                    legacy_ok,
                    Some(path),
                    None,
                    None,
                    legacy_value,
                    identity_value,
                    &mut checks,
                    &pool,
                )
                .await;
            }
        };
        let local_path = path.with_file_name("local.toml");
        let mut groups = base.groups;
        if local_path.is_file() {
            match parse_simple_toml(&local_path) {
                Ok(local) => {
                    for (group, values) in local.groups {
                        let Some(existing) = groups.get_mut(&group) else {
                            legacy_ok = false;
                            checks.push(check("legacy_config", false, serde_json::json!({"path": local_path.display().to_string(), "error": format!("未知配置组 {group}")})));
                            continue;
                        };
                        for (key, value) in values {
                            if !existing.contains_key(&key) {
                                legacy_ok = false;
                                checks.push(check("legacy_config", false, serde_json::json!({"path": local_path.display().to_string(), "error": format!("覆盖文件新增字段 {}.{}", group, key)})));
                                continue;
                            }
                            existing.insert(key, value);
                        }
                    }
                }
                Err(e) => {
                    legacy_ok = false;
                    checks.push(check(
                        "legacy_config",
                        false,
                        serde_json::json!({"path": local_path.display().to_string(), "error": e}),
                    ));
                }
            }
        }
        let config_dir = path.parent().unwrap_or(Path::new("."));
        resolve_paths(config_dir, &mut groups);
        let mut summary = Map::new();
        summary.insert("config".into(), Value::String(path.display().to_string()));
        summary.insert("root_fields".into(), root_map_value(&base.root));
        summary.insert("groups".into(), map_value(&groups));
        legacy_value = Some(Value::Object(summary));

        if legacy_ok {
            checks.push(check(
                "legacy_config",
                true,
                serde_json::json!({"path": path.display().to_string(), "overlay": local_path.is_file()}),
            ));
        }

        task_path = groups
            .get("workflow")
            .and_then(|g| g.get("task"))
            .and_then(Value::as_str)
            .map(PathBuf::from);
        let progress_path = groups
            .get("workflow")
            .and_then(|g| g.get("progress"))
            .and_then(Value::as_str)
            .map(PathBuf::from);
        identity_path = groups
            .get("user")
            .and_then(|g| g.get("identity"))
            .and_then(Value::as_str)
            .map(PathBuf::from);

        if let Some(path) = &identity_path {
            match std::fs::read_to_string(path)
                .and_then(|body| serde_json::from_str::<Value>(&body).map_err(|e| e.into()))
            {
                Ok(identity) => {
                    let user_valid = identity
                        .get("user")
                        .and_then(Value::as_str)
                        .is_some_and(valid_local_id);
                    let person_valid = identity
                        .get("person")
                        .and_then(Value::as_str)
                        .is_some_and(valid_local_id);
                    let binding_ok = user_valid && person_valid;
                    identity_value = Some(identity);
                    checks.push(check(
                        "identity_binding",
                        binding_ok,
                        serde_json::json!({
                            "path": path.display().to_string(),
                            "user_valid": user_valid,
                            "person_valid": person_valid,
                            "has_aip_binding": identity_value.as_ref().and_then(|v| v.get("aip")).is_some(),
                        }),
                    ));
                    if !binding_ok {
                        legacy_ok = false;
                    }
                }
                Err(e) => {
                    legacy_ok = false;
                    checks.push(check("identity_binding", false, serde_json::json!({"path": path.display().to_string(), "error": e.to_string()})));
                }
            }
        } else {
            legacy_ok = false;
            checks.push(check(
                "identity_binding",
                false,
                serde_json::json!({"error": "旧配置缺少 user.identity"}),
            ));
        }

        if let Some(path) = &task_path {
            match parse_simple_toml(path) {
                Ok(task) => {
                    let collection = task.root.get("collection").and_then(Value::as_str);
                    let variant = task.root.get("variant").and_then(Value::as_str);
                    let ok = collection.is_some_and(valid_local_id)
                        && variant.is_some_and(valid_local_id);
                    checks.push(check("task_file", ok, serde_json::json!({
                        "path": path.display().to_string(),
                        "collection": collection,
                        "variant": variant,
                        "include_video": task.root.get("include_video").and_then(Value::as_bool),
                    })));
                    if !ok {
                        legacy_ok = false;
                    }
                }
                Err(e) => {
                    legacy_ok = false;
                    checks.push(check(
                        "task_file",
                        false,
                        serde_json::json!({"path": path.display().to_string(), "error": e}),
                    ));
                }
            }
        } else {
            legacy_ok = false;
            checks.push(check(
                "task_file",
                false,
                serde_json::json!({"error": "旧配置缺少 workflow.task"}),
            ));
        }

        if let Some(path) = &progress_path {
            match parse_simple_toml(path) {
                Ok(progress) => {
                    let mut entries = progress.root;
                    for (section, value) in progress.groups {
                        entries.insert(section, Value::Object(value.into_iter().collect()));
                    }
                    let ok = entries.values().all(valid_progress_value);
                    checks.push(check("progress_file", ok, serde_json::json!({"path": path.display().to_string(), "entry_count": entries.len()})));
                    if !ok {
                        legacy_ok = false;
                    }
                }
                Err(e) => {
                    legacy_ok = false;
                    checks.push(check(
                        "progress_file",
                        false,
                        serde_json::json!({"path": path.display().to_string(), "error": e}),
                    ));
                }
            }
        } else {
            legacy_ok = false;
            checks.push(check(
                "progress_file",
                false,
                serde_json::json!({"error": "旧配置缺少 workflow.progress"}),
            ));
        }

        if let (Some(identity), Some(id_path)) = (identity_value.clone(), identity_path.as_ref()) {
            let configured = identity
                .get("aip")
                .and_then(|a| a.get("workspace"))
                .and_then(Value::as_str)
                .unwrap_or("aip");
            let derived = id_path.parent().unwrap_or(Path::new(".")).join(configured);
            let derived = derived.canonicalize().unwrap_or(derived);
            let target = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
            checks.push(check(
                "workspace_binding",
                derived == target,
                serde_json::json!({"identity_workspace": derived.display().to_string(), "target": target.display().to_string()}),
            ));
        }
    } else {
        checks.push(check(
            "legacy_config",
            true,
            serde_json::json!({"note": "未指定旧配置；只检查新工作区"}),
        ));
    }

    if let Some(pool) = &pool {
        if let Some(identity) = &identity_value {
            let aip = identity.get("aip");
            let pid = aip.and_then(|v| v.get("person_id")).and_then(Value::as_str);
            let revision = aip
                .and_then(|v| v.get("person_revision"))
                .and_then(Value::as_str);
            let tree = aip.and_then(|v| v.get("tree_hash")).and_then(Value::as_str);
            if let Some(pid) = pid {
                let person_exists: Option<(String,)> =
                    sqlx::query_as("SELECT person_id FROM people WHERE person_id=?")
                        .bind(pid)
                        .fetch_optional(pool)
                        .await?;
                let mut revision_exists = true;
                if let Some(revision) = revision {
                    revision_exists = sqlx::query_as::<_, (String,)>(
                        "SELECT commit_id FROM commits WHERE commit_id=? AND person_id=?",
                    )
                    .bind(revision)
                    .bind(pid)
                    .fetch_optional(pool)
                    .await?
                    .is_some();
                }
                let mut tree_matches = true;
                if let (Some(revision), Some(tree)) = (revision, tree) {
                    tree_matches = sqlx::query_as(
                        "SELECT tree_hash FROM commits WHERE commit_id=? AND person_id=?",
                    )
                    .bind(revision)
                    .bind(pid)
                    .fetch_optional(pool)
                    .await?
                    .map(|(actual,): (String,)| actual == tree)
                    .unwrap_or(false);
                }
                let ok = person_exists.is_some() && revision_exists && tree_matches;
                checks.push(check(
                    "person_revision_binding",
                    ok,
                    serde_json::json!({
                        "person_id": pid,
                        "person_revision": revision,
                        "person_exists": person_exists.is_some(),
                        "revision_exists": revision_exists,
                        "tree_hash_matches": tree_matches,
                    }),
                ));
            } else {
                checks.push(check(
                    "person_revision_binding",
                    false,
                    serde_json::json!({"error": "identity 缺少 aip.person_id"}),
                ));
            }
        } else if legacy_config.is_some() {
            checks.push(check(
                "person_revision_binding",
                false,
                serde_json::json!({"error": "identity 缺少 aip 绑定"}),
            ));
        }
    }

    finalize(
        root,
        initialized,
        config_ok,
        legacy_ok,
        legacy_config,
        identity_path.as_deref(),
        task_path.as_deref(),
        legacy_value,
        identity_value,
        &mut checks,
        &pool,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn finalize(
    root: &Path,
    initialized: bool,
    config_ok: bool,
    legacy_ok: bool,
    legacy_config: Option<&Path>,
    identity_path: Option<&Path>,
    _task_path: Option<&Path>,
    legacy: Option<Value>,
    _identity: Option<Value>,
    checks: &mut [PreflightCheck],
    pool: &Option<SqlitePool>,
) -> Result<PreflightReport> {
    let mut tasks = Vec::new();
    if let Some(pool) = pool {
        let rows: Vec<(String, String, String)> = sqlx::query_as(
            "SELECT task_id, state, title FROM tasks \
             WHERE state IN ('Draft','Clarifying','Planned','AwaitingApproval','Running','Paused','ReviewRequired','NeedsHuman') \
             ORDER BY updated_at DESC LIMIT 50",
        )
        .fetch_all(pool)
        .await?;
        tasks = rows
            .into_iter()
            .map(|(task_id, state, title)| TaskSummary {
                task_id,
                state,
                title,
            })
            .collect();
    }
    let ready = initialized && config_ok && legacy_ok && checks.iter().all(|c| c.ok);
    Ok(PreflightReport {
        root: root.display().to_string(),
        initialized,
        ready,
        legacy_config: legacy_config.map(|p| p.display().to_string()),
        identity: identity_path.map(|p| p.display().to_string()),
        checks: checks.to_vec(),
        legacy,
        tasks,
    })
}
