//! Person-scoped source files. Never execute project code.
use crate::{
    error::{AipError, Result},
    ids,
    services::tools::ToolCtx,
};
use serde_json::{json, Value};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::io::AsyncWriteExt;

const LIMIT: usize = 256 * 1024;
fn invalid() -> AipError {
    AipError::Usage("请检查项目名、相对路径和工具参数".into())
}

fn child(root: &Path, name: &str) -> Result<PathBuf> {
    if name.is_empty()
        || name.starts_with('.')
        || name.contains(['/', '\\', ':'])
        || name.chars().any(char::is_control)
    {
        return Err(invalid());
    }
    let path = root.join(name);
    match path.symlink_metadata() {
        Ok(m) if m.is_symlink() || !(m.is_dir() || m.is_file()) => {
            return Err(AipError::PathEscaped(name.into()))
        }
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
        _ => {}
    }
    Ok(path)
}

fn source(path: &Path) -> Result<String> {
    let m = path.metadata()?;
    if !m.is_file() || m.len() > LIMIT as u64 {
        return Err(AipError::Usage("仅支持 256 KiB 以内的文本文件".into()));
    }
    Ok(fs::read_to_string(path)?)
}

fn browse(root: &Path, query: Option<&str>, projects: bool) -> Result<Value> {
    let mut pending = vec![root.to_owned()];
    let mut items = vec![];
    let mut scanned = 0;
    let mut bytes = 0;
    while let Some(dir) = pending.pop() {
        if !dir.try_exists()? {
            continue;
        }
        for entry in fs::read_dir(&dir)? {
            scanned += 1;
            if scanned > 1000 {
                return Ok(json!({"items":items,"truncated":true}));
            }
            let name = entry?.file_name();
            let Some(name) = name.to_str() else { continue };
            let Ok(path) = child(&dir, name) else {
                continue;
            };
            let rel = path.strip_prefix(root).unwrap();
            if let Some(q) = query {
                if path.is_dir() {
                    if !matches!(name, "target" | "node_modules" | "venv" | "__pycache__") {
                        pending.push(path)
                    }
                    continue;
                }
                let Ok(text) = source(&path) else { continue };
                for (i, line) in text.lines().enumerate() {
                    if line.contains(q) {
                        items.push(json!({"path":rel,"line":i+1,"text":line.chars().take(160).collect::<String>()}));
                        bytes += items.last().unwrap().to_string().len();
                        if items.len() >= 50 || bytes > 24000 {
                            return Ok(json!({"items":items,"truncated":true}));
                        }
                    }
                }
            } else if !projects || path.is_dir() {
                items.push(json!({"name":name,"directory":path.is_dir()}));
                bytes += items.last().unwrap().to_string().len();
                if bytes > 24000 {
                    return Ok(json!({"items":items,"truncated":true}));
                }
            }
        }
    }
    Ok(json!({"items":items,"truncated":false}))
}

async fn check(text: String) -> Result<Value> {
    let mut proc = tokio::process::Command::new("python3")
        .args([
            "-I",
            "-S",
            "-c",
            "import sys; compile(sys.stdin.buffer.read().decode('utf8'), '<source>', 'exec')",
        ])
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    proc.stdin
        .take()
        .unwrap()
        .write_all(text.as_bytes())
        .await?;
    let out = proc.wait_with_output().await?;
    Ok(
        json!({"syntax_ok":out.status.success(),"diagnostic":String::from_utf8_lossy(&out.stderr).chars().rev().take(1000).collect::<Vec<_>>().into_iter().rev().collect::<String>()}),
    )
}

pub(crate) async fn execute(tool: &str, p: &Value, ctx: &ToolCtx<'_>) -> Result<Value> {
    let root = child(
        &child(&child(ctx.ws_root, "people")?, ctx.person_id)?,
        "code",
    )?;
    let param = |k: &str| p[k].as_str().ok_or_else(invalid);
    if tool == "code.list" && p.get("project").is_none() && p.get("path").is_none() {
        return browse(&root, None, true);
    }
    let project = param("project")?;
    if project.len() > 64
        || !project
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
    {
        return Err(invalid());
    }
    let mut path = child(&root, project)?;
    if tool == "code.search" {
        let q = param("query")?;
        if q.is_empty() {
            return Err(invalid());
        }
        return browse(&path, Some(q), false);
    }
    if p.get("path").is_some() || tool != "code.list" {
        for name in param("path")?.split('/') {
            path = child(&path, name)?
        }
    }
    match tool {
        "code.list" => browse(&path, None, false),
        "code.check" if path.extension().is_some_and(|e| e == "py") => {
            tokio::time::timeout(Duration::from_secs(10), check(source(&path)?))
                .await
                .map_err(|_| AipError::Usage("语法检查超时".into()))?
        }
        "code.read" => {
            let text = source(&path)?;
            let start = match p.get("start_line") {
                None => 1,
                Some(v) => v
                    .as_u64()
                    .filter(|n| *n > 0 && *n <= LIMIT as u64)
                    .ok_or_else(invalid)? as usize,
            };
            let mut content = String::new();
            let mut next = None;
            let mut size = 0;
            for (i, line) in text.split_inclusive('\n').enumerate().skip(start - 1) {
                size += json!(line).to_string().len();
                if size > 28000 || i >= start + 399 {
                    if content.is_empty() {
                        return Err(AipError::Usage("单行过长".into()));
                    }
                    next = Some(i + 1);
                    break;
                }
                content.push_str(line)
            }
            Ok(
                json!({"content":content,"sha256":ids::sha256_hex(text.as_bytes()),"next_line":next}),
            )
        }
        "code.write" => {
            static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
            let content = param("content")?.as_bytes();
            if content.len() > LIMIT {
                return Err(AipError::Usage("文件超过 256 KiB".into()));
            }
            let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let parent = path.parent().unwrap();
            fs::create_dir_all(parent)?;
            let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
            tmp.write_all(content)?;
            if let Some(expected) = p.get("sha256") {
                if expected != &ids::sha256_hex(source(&path)?.as_bytes()) {
                    return Err(AipError::Usage("文件已变化，请重新读取".into()));
                }
                tmp.as_file()
                    .set_permissions(path.metadata()?.permissions())?;
                tmp.persist(path).map_err(|e| e.error)?;
            } else {
                tmp.persist_noclobber(path).map_err(|e| e.error)?;
            }
            Ok(json!({"ok":true,"sha256":ids::sha256_hex(content)}))
        }
        _ => Err(invalid()),
    }
}
