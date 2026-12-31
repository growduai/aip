//! Person-scoped source files. Chat tools never execute project code. Tests require explicit snapshot confirmation.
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

pub(super) async fn check(text: String) -> Result<Value> {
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
        "code.list" => {
            let mut listing = browse(&path, None, false)?;
            if p.get("path").is_none() {
                if let Ok(state) = snapshot(ctx.ws_root, ctx.person_id, project, None, false).await
                {
                    listing["approved_python_snapshot"] = if state["reusable"] == true {
                        state["snapshot"].clone()
                    } else {
                        Value::Null
                    };
                }
            }
            Ok(listing)
        }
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
        "code.diff" => {
            let old = if path.try_exists()? {
                source(&path)?
            } else {
                String::new()
            };
            let new = param("content")?;
            if new.len() > LIMIT {
                return Err(invalid());
            }
            let diff = similar::TextDiff::from_lines(old.as_str(), new)
                .unified_diff()
                .header("current", "proposed")
                .to_string();
            Ok(json!({"diff":diff,"sha256":ids::sha256_hex(old.as_bytes()),"exists":path.exists()}))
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

/// Only regular Python files are copied. No commands from the project are used to launch tests.
pub async fn project(root: &Path, pid: &str, name: &str, confirm: Option<&str>) -> Result<Value> {
    snapshot(root, pid, name, confirm, true).await
}

fn receipt(root: &Path, pid: &str, digest: &str) -> Result<PathBuf> {
    child(
        &child(&child(&child(root, "people")?, pid)?, "test-reports")?,
        digest,
    )
}

/// Owner-only decision. Recompute the current snapshot before changing its label.
pub async fn mark_reusable(
    root: &Path,
    pid: &str,
    name: &str,
    expected: &str,
    approve: bool,
) -> Result<Value> {
    let mut state = snapshot(root, pid, name, None, false).await?;
    if state["snapshot"] != expected || state["tests"]["ok"] != true {
        return Err(AipError::Conflict("请先核对此版本并通过测试".into()));
    }
    let path = receipt(root, pid, expected)?;
    state["tests"]["approved_at"] = if approve {
        json!(ids::now_iso())
    } else {
        Value::Null
    };
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
    tmp.write_all(&serde_json::to_vec(&state["tests"])?)?;
    tmp.persist(path).map_err(|e| e.error)?;
    state["reusable"] = json!(approve);
    Ok(state)
}

async fn snapshot(
    root: &Path,
    pid: &str,
    name: &str,
    confirm: Option<&str>,
    git: bool,
) -> Result<Value> {
    let base = child(&child(&child(&child(root, "people")?, pid)?, "code")?, name)?;
    let mut pending = vec![base.clone()];
    let temp = tempfile::tempdir()?;
    let mut files = std::collections::BTreeMap::new();
    let mut count = 0;
    let mut total = 0;
    while let Some(dir) = pending.pop() {
        for e in fs::read_dir(dir)? {
            count += 1;
            if count > 1000 {
                return Err(invalid());
            }
            let e = e?;
            let name = e.file_name();
            let name = name.to_str().ok_or_else(invalid)?;
            if name.starts_with('.')
                || matches!(name, "venv" | "__pycache__" | "node_modules" | "target")
            {
                continue;
            }
            let path = child(e.path().parent().unwrap(), name)?;
            if path.is_dir() {
                pending.push(path);
                continue;
            }
            if !name.ends_with(".py") {
                continue;
            }
            let text = source(&path)?;
            total += text.len();
            if total > 8 * 1024 * 1024 {
                return Err(AipError::Usage("代码快照上限 8 MiB".into()));
            }
            let rel = path.strip_prefix(&base).unwrap();
            let out = temp.path().join(rel);
            fs::create_dir_all(out.parent().unwrap())?;
            fs::write(&out, &text)?;
            files.insert(rel.to_owned(), ids::sha256_hex(text.as_bytes()));
        }
    }
    if files.is_empty() {
        return Err(AipError::Usage("项目没有 Python 源码".into()));
    }
    let digest = ids::sha256_hex(&serde_json::to_vec(&(pid, name, &files))?);
    let mut result = json!({"snapshot":digest,"files":files});
    let saved = receipt(root, pid, &digest)?;
    result["reusable"] = json!(false);
    if confirm.is_none() && saved.is_file() {
        let tests: Value = serde_json::from_str(&source(&saved)?)?;
        result["reusable"] = json!(tests["ok"] == true && tests["approved_at"].is_string());
        result["tests"] = tests;
    }
    if git && base.join(".git").is_dir() {
        let status = std::process::Command::new("git")
            .current_dir(&base)
            .args([
                "--no-optional-locks",
                "-c",
                "core.fsmonitor=false",
                "status",
                "--short",
                "--untracked-files=no",
            ])
            .output()?;
        if status.status.success() {
            result["git_status"] = json!(String::from_utf8_lossy(&status.stdout));
        }
    }
    if let Some(hash) = confirm {
        if hash != digest {
            return Err(AipError::Conflict("快照不匹配，请重新检查".into()));
        }
        let work = temp.path().canonicalize()?;
        let mut cmd = super::runner::command(
            if cfg!(target_os = "macos") && Path::new("/opt/homebrew/bin/python3").exists() {
                Path::new("/opt/homebrew/bin/python3")
            } else {
                Path::new("/usr/bin/python3")
            },
            &work,
            &work,
            true,
        )?;
        cmd.args([
            "-I",
            "-S",
            "-B",
            "-c",
            r#"import sys,io,unittest,json,traceback,contextlib,pathlib
buf=io.StringIO()
sys.path.insert(0,'.')
with contextlib.redirect_stdout(buf),contextlib.redirect_stderr(buf):
 try:
  for f in pathlib.Path('.').rglob('*.py'): compile(f.read_bytes(),str(f),'exec')
  r=unittest.TextTestRunner(stream=buf).run(unittest.defaultTestLoader.discover('.'))
  ok=r.wasSuccessful() and r.testsRun>len(r.skipped)
 except Exception:
  traceback.print_exc(file=buf)
  ok=False
print(json.dumps(dict(ok=ok,diagnostic=buf.getvalue()[-16000:])))"#,
        ]);
        let bytes = super::runner::run(cmd, vec![], 20).await?;
        let raw: Value = serde_json::from_slice(&bytes)?;
        result["tests"] =
            json!({"ok":raw["ok"]==true,"diagnostic":raw["diagnostic"],"tested_at":ids::now_iso()});
        let receipts = child(base.parent().unwrap().parent().unwrap(), "test-reports")?;
        fs::create_dir_all(&receipts)?;
        let mut tmp = tempfile::NamedTempFile::new_in(&receipts)?;
        tmp.write_all(&serde_json::to_vec(&result["tests"])?)?;
        tmp.persist(receipts.join(&digest)).map_err(|e| e.error)?;
    }
    Ok(result)
}
#[cfg(test)]
mod tests {
    #[tokio::test]
    #[ignore = "requires host OS sandbox"]
    async fn strict_project() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let base = root.join("people/p/code/demo");
        std::fs::create_dir_all(&base).unwrap();
        std::fs::write(base.join("test_add.py"),"import unittest\nclass Case(unittest.TestCase):\n def test_add(self): self.assertEqual(1+2,3)\n").unwrap();
        let digest = super::project(root, "p", "demo", None).await.unwrap()["snapshot"]
            .as_str()
            .unwrap()
            .to_owned();
        let report = super::project(root, "p", "demo", Some(&digest))
            .await
            .unwrap();
        assert_eq!(report["tests"]["ok"], true, "{report}");
        assert_eq!(
            super::mark_reusable(root, "p", "demo", &digest, true)
                .await
                .unwrap()["reusable"],
            true
        );
        assert_eq!(
            super::project(root, "p", "demo", None).await.unwrap()["reusable"],
            true
        );
        assert_eq!(
            super::mark_reusable(root, "p", "demo", &digest, false)
                .await
                .unwrap()["reusable"],
            false
        );
        super::mark_reusable(root, "p", "demo", &digest, true)
            .await
            .unwrap();
        std::fs::write(base.join("other.py"), "a=2").unwrap();
        assert_eq!(
            super::project(root, "p", "demo", None).await.unwrap()["reusable"],
            false
        );
        assert!(super::mark_reusable(root, "p", "demo", &digest, true)
            .await
            .is_err());
        assert!(super::project(root, "p", "demo", Some(&digest))
            .await
            .is_err());
    }
}
pub(super) mod studio;

/// Owner-only installation. Existing versions must be explicitly removed first.
#[cfg(unix)]
pub async fn install_text(
    pool: &sqlx::SqlitePool,
    root: &Path,
    pid: &str,
    name: &str,
    digest: &str,
    description: &str,
) -> Result<Value> {
    use std::os::unix::fs::PermissionsExt;
    super::capability::ensure_person_loaded(pool, pid, "aip.code").await?;
    let state = snapshot(root, pid, name, None, false).await?;
    if state["snapshot"] != digest || state["reusable"] != true {
        return Err(AipError::Conflict(
            "请先测试并确认当前源码版本可复用".into(),
        ));
    }
    let project = child(&child(&child(&child(root, "people")?, pid)?, "code")?, name)?;
    let text = source(&child(&project, "main.py")?)?;
    if state["files"]["main.py"] != ids::sha256_hex(text.as_bytes())
        || state["files"].as_object().unwrap().len() != 2
        || !state["files"]["test_main.py"].is_string()
        || !text.lines().any(|l| l.starts_with("def transform("))
    {
        return Err(AipError::Usage(
            "需要独立的 main.py 文本转换函数和 test_main.py".into(),
        ));
    }
    let id = format!(
        "local-{}",
        &ids::sha256_hex(&serde_json::to_vec(&(pid, name))?)[..20]
    );
    let version = format!("0.1.0+{}", &digest[..12]);
    let manifest = json!({"id":id,"version":version,"protocol":1,"entry":"entry.py","permissions":[],"operations":["text.transform"],"chat_operations":{"text.transform":description.trim()},"meta":{"name":name,"summary":description.trim()}});
    let parent = child(root, "local-extensions")?;
    fs::create_dir_all(&parent)?;
    let dir = tempfile::Builder::new().prefix(&id).tempdir_in(parent)?;
    let entry = dir.path().join("entry.py");
    fs::write(
        &entry,
        format!(
            "#!/usr/bin/env python3\n{text}\n{}",
            include_str!("kit/prototype.py")
        ),
    )?;
    fs::set_permissions(&entry, fs::Permissions::from_mode(0o700))?;
    fs::write(
        dir.path().join("capability.toml"),
        toml::to_string(&manifest).map_err(|_| invalid())?,
    )?;
    let installed = super::capability::load(dir.path())?;
    super::capability::install(pool, &installed).await?;
    let _ = dir.keep();
    Ok(json!({"id":id,"version":version,"enabled":false}))
}
