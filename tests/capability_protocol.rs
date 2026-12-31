#![cfg(unix)]

use aip::app::capability::{self, CapabilityResponse};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{os::unix::fs::PermissionsExt, path::Path};

fn sha(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn fixture(root: &Path, id: &str, protocol: u32) -> std::path::PathBuf {
    let cap = root.join(id);
    std::fs::create_dir_all(cap.join("bin")).unwrap();
    let output = b"fixture artifact\n";
    let output_hash = sha(output);
    let program = format!(
        "#!/bin/sh\npayload=$(cat)\nrid=$(printf '%s' \"$payload\" | sed -n 's/.*\"request_id\":\"\\([^\"]*\\)\".*/\\1/p')\nmkdir -p out\nprintf 'fixture artifact\\n' > out/result.txt\nprintf '{{\"protocol\":1,\"request_id\":\"%s\",\"ok\":true,\"artifacts\":[{{\"kind\":\"document\",\"path\":\"out/result.txt\",\"sha256\":\"{output_hash}\"}}]}}' \"$rid\"\n"
    );
    let entry = cap.join("bin/fixture");
    std::fs::write(&entry, program).unwrap();
    let mut perms = std::fs::metadata(&entry).unwrap().permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&entry, perms).unwrap();
    std::fs::write(
        cap.join("capability.toml"),
        format!(
            "id=\"{id}\"\nversion=\"0.2.0\"\nprotocol={protocol}\nentry=\"bin/fixture\"\noperations=[\"document.propose\"]\npermissions=[\"input.read\",\"output.write\"]\n"
        ),
    )
    .unwrap();
    cap
}

#[test]
fn discovery_checks_protocol_entry_and_duplicate_ids() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("extensions");
    std::fs::create_dir_all(&dir).unwrap();
    fixture(&dir, "lesson", 1);
    let found = capability::discover(std::slice::from_ref(&dir)).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].manifest.id, "lesson");

    let incompatible = fixture(temp.path(), "future", 2);
    assert!(capability::load(&incompatible)
        .unwrap_err()
        .to_string()
        .contains("PROTOCOL_UNSUPPORTED"));
    let other = temp.path().join("duplicate");
    std::fs::create_dir_all(&other).unwrap();
    fixture(&other, "lesson", 1);
    assert!(capability::discover(&[dir, other])
        .unwrap_err()
        .to_string()
        .contains("id 冲突"));
}

#[tokio::test]
async fn invocation_roundtrip_validates_request_and_artifact_hash() {
    let temp = tempfile::tempdir().unwrap();
    let cap_dir = fixture(temp.path(), "lesson", 1);
    let installed = capability::load(&cap_dir).unwrap();
    let task = temp.path().join("task");
    std::fs::create_dir_all(&task).unwrap();
    let input = b"approved source";
    std::fs::write(task.join("source.md"), input).unwrap();
    let request = json!({
        "protocol": 1,
        "request_id": "req-1",
        "task_id": "task-1",
        "capability": "lesson",
        "operation": "document.propose",
        "inputs": [{"kind":"document", "path":"source.md", "sha256":sha(input)}],
        "output_dir": "out",
        "options": {}
    });
    let response: CapabilityResponse = capability::invoke(
        &installed,
        "document.propose",
        &task,
        request.clone(),
        5,
        None,
    )
    .await
    .unwrap();
    assert!(response.ok);
    assert_eq!(response.artifacts.len(), 1);

    let mut changed = request;
    changed["inputs"][0]["sha256"] = json!(sha(b"different"));
    assert!(
        capability::invoke(&installed, "document.propose", &task, changed, 5, None)
            .await
            .unwrap_err()
            .to_string()
            .contains("INPUT_CHANGED")
    );
    assert!(
        capability::invoke(&installed, "document.unknown", &task, json!({}), 5, None)
            .await
            .unwrap_err()
            .to_string()
            .contains("未声明操作")
    );
}

#[tokio::test]
async fn workspace_requires_install_enable_and_explicit_permission_grants() {
    let temp = tempfile::tempdir().unwrap();
    let workspace = temp.path().join("workspace");
    aip::app::workspace::init(&workspace, false).await.unwrap();
    let pool = aip::app::open_workspace(&workspace).await.unwrap();
    let cap_dir = fixture(temp.path(), "lesson", 1);
    let installed = capability::load(&cap_dir).unwrap();

    assert!(capability::ensure_authorized(&pool, &installed)
        .await
        .is_err());
    capability::install(&pool, &installed).await.unwrap();
    assert!(capability::ensure_authorized(&pool, &installed)
        .await
        .is_err());
    capability::set_enabled(&pool, "lesson", true)
        .await
        .unwrap();
    assert!(capability::ensure_authorized(&pool, &installed)
        .await
        .is_err());
    for permission in &installed.manifest.permissions {
        capability::grant(&pool, &installed, permission, "test-user")
            .await
            .unwrap();
    }
    capability::ensure_authorized(&pool, &installed)
        .await
        .unwrap();
    capability::revoke(&pool, "lesson", "output.write")
        .await
        .unwrap();
    assert!(capability::ensure_authorized(&pool, &installed)
        .await
        .is_err());
    assert_eq!(
        capability::list(&pool).await.unwrap()[0].granted,
        vec!["input.read"]
    );
    capability::uninstall(&pool, "lesson").await.unwrap();
    assert!(capability::ensure_authorized(&pool, &installed)
        .await
        .is_err());
    pool.close().await;
}

#[tokio::test]
async fn task_runs_capability_step_once_and_holds_review_gate() {
    use aip::app::task::{self, StepSpec};
    let temp = tempfile::tempdir().unwrap();
    let workspace = temp.path().join("workspace");
    aip::app::workspace::init(&workspace, false).await.unwrap();
    let pool = aip::app::open_workspace(&workspace).await.unwrap();
    let person = aip::app::person::create(&pool, &workspace.join("people"), "Fixture", "task test")
        .await
        .unwrap();
    let cap_dir = fixture(temp.path(), "lesson", 1);
    let installed = capability::load(&cap_dir).unwrap();
    aip::app::person::update(
        &pool,
        &workspace.join("people"),
        &person.person_id,
        None,
        None,
        Some("archived"),
    )
    .await
    .unwrap();
    capability::install(&pool, &installed).await.unwrap();
    aip::app::person::update(
        &pool,
        &workspace.join("people"),
        &person.person_id,
        None,
        None,
        Some("active"),
    )
    .await
    .unwrap();
    for permission in &installed.manifest.permissions {
        capability::grant(&pool, &installed, permission, "test-user")
            .await
            .unwrap();
    }
    capability::set_enabled(&pool, "lesson", true)
        .await
        .unwrap();
    assert!(
        capability::ensure_person_loaded(&pool, &person.person_id, "lesson")
            .await
            .is_err()
    );
    capability::set_person(&pool, &person.person_id, "lesson", true)
        .await
        .unwrap();
    let request = json!({
        "protocol": 1,
        "operation": "document.propose",
        "inputs": [],
        "output_dir": "out",
        "options": {}
    });
    let steps = vec![
        StepSpec {
            kind: "tool".into(),
            name: Some("lesson".into()),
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
    let task_id = task::create(
        &pool,
        &person.person_id,
        "capability task",
        "produce a fixture",
        &steps,
    )
    .await
    .unwrap();
    let tool_step_id: (String,) =
        sqlx::query_as("SELECT step_id FROM task_steps WHERE task_id=? AND kind='tool'")
            .bind(&task_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        task::run(&pool, &workspace, &task_id).await.unwrap(),
        "ReviewRequired"
    );
    // 模拟回执已写入、步骤尚未完成时退出。撤权后恢复仍应回到审阅门。
    capability::revoke(&pool, "lesson", "output.write")
        .await
        .unwrap();
    sqlx::query("UPDATE tasks SET state='Running' WHERE task_id=?")
        .bind(&task_id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE task_steps SET status=CASE kind WHEN 'tool' THEN 'running' ELSE 'pending' END, \
         output_refs='{}' WHERE task_id=?",
    )
    .bind(&task_id)
    .execute(&pool)
    .await
    .unwrap();
    pool.close().await;
    let pool = aip::app::open_workspace(&workspace).await.unwrap();
    assert_eq!(
        task::run(&pool, &workspace, &task_id).await.unwrap(),
        "ReviewRequired"
    );
    let restored: String =
        sqlx::query_scalar("SELECT output_refs FROM task_steps WHERE task_id=? AND kind='tool'")
            .bind(&task_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(restored.contains("result.txt"));
    let invocations: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM capability_invocations WHERE task_id=?")
            .bind(&task_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(invocations, 1);
    assert_eq!(task::accept(&pool, &task_id).await.unwrap(), ());
    let state: (String,) = sqlx::query_as("SELECT state FROM tasks WHERE task_id=?")
        .bind(&task_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(state.0, "Completed");
    let receipt: (String, String) =
        sqlx::query_as("SELECT state, response_json FROM capability_invocations WHERE task_id=?")
            .bind(&task_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(receipt.0, "completed");
    assert!(receipt.1.contains("result.txt"));
    sqlx::query("UPDATE tasks SET state='NeedsHuman' WHERE task_id=?")
        .bind(&task_id)
        .execute(&pool)
        .await
        .unwrap();
    let reset = task::resolve_step(&pool, &task_id, &tool_step_id.0, false, None).await;
    assert!(reset.unwrap_err().to_string().contains("完成回执"));
    pool.close().await;
}

#[tokio::test]
async fn cli_stops_before_unauthorized_execution_and_after_unknown_outcomes() {
    use std::{fs, process::Command, time::Duration};
    let temp = tempfile::tempdir().unwrap();
    let ws = temp.path().join("workspace");
    aip::app::workspace::init(&ws, false).await.unwrap();
    let pool = aip::app::open_workspace(&ws).await.unwrap();
    let person = aip::app::person::create(&pool, &ws.join("people"), "Fixture", "cli")
        .await
        .unwrap();
    let dir = fixture(temp.path(), "lesson", 1);
    let entry = dir.join("bin/fixture");
    fs::write(
        &entry,
        "#!/bin/sh\ncat >/dev/null\necho started >> calls\nexec sleep 3\n",
    )
    .unwrap();
    let cap = capability::load(&dir).unwrap();
    capability::install(&pool, &cap).await.unwrap();
    capability::set_enabled(&pool, "lesson", true)
        .await
        .unwrap();
    assert!(
        capability::ensure_person_loaded(&pool, &person.person_id, "lesson")
            .await
            .is_err()
    );
    capability::set_person(&pool, &person.person_id, "lesson", true)
        .await
        .unwrap();
    let command = || {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_aip"));
        cmd.arg("--workspace").arg(&ws).args(["--json", "task"]);
        cmd
    };
    let cli = |args: &[&str]| {
        let output = command().args(args).output().unwrap();
        assert!(output.status.success(), "{:?}", output);
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()["data"].clone()
    };
    let create = |seconds: u64| {
        let file = temp.path().join("steps.json");
        let request =
            json!({"operation":"document.propose","output_dir":"out","timeout_secs":seconds});
        fs::write(&file,json!([{"kind":"tool","name":"lesson","content":request.to_string()},{"kind":"review"},{"kind":"deliver"}]).to_string()).unwrap();
        cli(&[
            "create",
            "--person",
            &person.person_id,
            "--title",
            "fixture",
            "--goal",
            "test",
            "--steps",
            file.to_str().unwrap(),
        ])["task_id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let denied = create(1);
    assert_eq!(cli(&["run", &denied])["state"], "Failed");
    assert!(cli(&["show", &denied])["stop_reason"]
        .to_string()
        .contains("缺少权限"));
    for permission in &cap.manifest.permissions {
        capability::grant(&pool, &cap, permission, "test")
            .await
            .unwrap();
    }
    let manifest = dir.join("capability.toml");
    let original = fs::read_to_string(&manifest).unwrap();
    let changed = create(1);
    fs::write(&manifest, original.replace("0.2.0", "0.3.0")).unwrap();
    assert_eq!(cli(&["run", &changed])["state"], "Failed");
    assert!(cli(&["show", &changed])["stop_reason"]
        .to_string()
        .contains("已变化"));
    fs::write(&manifest, original).unwrap();
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM capability_invocations")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    let timeout = create(1);
    assert_eq!(cli(&["run", &timeout])["state"], "NeedsHuman");
    let state: String =
        sqlx::query_scalar("SELECT state FROM capability_invocations WHERE task_id=?")
            .bind(&timeout)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(state, "needs_human");
    let id = create(15);
    let info = cli(&["show", &id]);
    let step = info["steps"][0]["step_id"].as_str().unwrap();
    let calls = ws.join("staging/tasks").join(&id).join(step).join("calls");
    let mut child = command().args(["run", &id]).spawn().unwrap();
    for _ in 0..200 {
        if calls.exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    child.kill().unwrap();
    child.wait().unwrap();
    assert_eq!(cli(&["resume", &id])["state"], "NeedsHuman");
    assert!(!command()
        .args(["resume", &id])
        .output()
        .unwrap()
        .status
        .success());
    assert_eq!(fs::read_to_string(calls).unwrap(), "started\n");
    pool.close().await;
}

#[tokio::test]
async fn dependency_graph_is_checked_for_each_person_and_each_invocation() {
    let temp = tempfile::tempdir().unwrap();
    let ws = temp.path().join("ws");
    aip::app::workspace::init(&ws, false).await.unwrap();
    let pool = aip::app::open_workspace(&ws).await.unwrap();
    let a = aip::app::person::create(&pool, &ws.join("people"), "A", "")
        .await
        .unwrap()
        .person_id;
    let b = aip::app::person::create(&pool, &ws.join("people"), "B", "")
        .await
        .unwrap()
        .person_id;
    for (name, deps) in [
        ("base", ""),
        ("mid", "base='^0.2'"),
        ("top", "mid='=0.2.0'"),
        ("bad", "base='>=1.0'"),
        ("cycle", "loop='*'"),
        ("loop", "cycle='*'"),
        ("missing", "unknown='*'"),
        ("invalid", "base='oops'"),
        ("selfref", "selfref='*'"),
    ] {
        let dir = fixture(temp.path(), name, 1);
        let file = dir.join("capability.toml");
        let body = std::fs::read_to_string(&file).unwrap();
        std::fs::write(file, format!("{body}\n[dependencies]\n{deps}\n")).unwrap();
        if matches!(name, "invalid" | "selfref") {
            assert!(capability::load(&dir).is_err());
            continue;
        }
        let cap = capability::load(&dir).unwrap();
        capability::install(&pool, &cap).await.unwrap();
        capability::set_enabled(&pool, name, true).await.unwrap();
        for permission in &cap.manifest.permissions {
            capability::grant(&pool, &cap, permission, "test")
                .await
                .unwrap();
        }
    }
    for (id, reason) in [
        ("bad", ">=1.0"),
        ("cycle", "循环依赖"),
        ("missing", "未安装"),
    ] {
        let cap = capability::load(&temp.path().join(id)).unwrap();
        let err = capability::ensure_authorized(&pool, &cap)
            .await
            .unwrap_err()
            .to_string();
        assert!(err.contains(reason), "{err}");
    }
    for id in ["base", "mid", "top"] {
        capability::set_person(&pool, &a, id, true).await.unwrap();
    }
    assert!(capability::set_person(&pool, &b, "top", true)
        .await
        .is_err());
    capability::ensure_person_loaded(&pool, &a, "top")
        .await
        .unwrap();
    capability::set_person(&pool, &a, "base", false)
        .await
        .unwrap();
    assert!(capability::ensure_person_loaded(&pool, &a, "top")
        .await
        .is_err());
    let report = capability::person_report(&pool, &a).await.unwrap();
    let top = report.iter().find(|c| c.id == "top").unwrap();
    assert!(top.loaded && !top.ready && top.issues.join("").contains("base"));
    capability::set_person(&pool, &a, "base", true)
        .await
        .unwrap();
    capability::set_enabled(&pool, "base", false).await.unwrap();
    let cap = capability::load(&temp.path().join("top")).unwrap();
    assert!(capability::ensure_authorized(&pool, &cap).await.is_err());
    capability::set_person(&pool, &a, "top", false)
        .await
        .unwrap();
}

#[tokio::test]
async fn third_party_chat_proposal_requires_user_run_and_review() {
    use aip::{
        app::{person, task},
        services::tools::{execute, ToolCtx},
    };
    let temp = tempfile::tempdir().unwrap();
    let ws = temp.path().join("workspace");
    aip::app::workspace::init(&ws, false).await.unwrap();
    let pool = aip::app::open_workspace(&ws).await.unwrap();
    let a = person::create(&pool, &ws.join("people"), "A", "")
        .await
        .unwrap();
    let b = person::create(&pool, &ws.join("people"), "B", "")
        .await
        .unwrap();
    let ctx = ToolCtx {
        pool: &pool,
        person_id: &a.person_id,
        ws_root: &ws,
    };
    let other = ToolCtx {
        person_id: &b.person_id,
        ..ctx
    };
    let dir = fixture(temp.path(), "proofreader", 1);
    let path = dir.join("capability.toml");
    let body = std::fs::read_to_string(&path)
        .unwrap()
        .replace("document.propose", "text.proof");
    std::fs::write(
        path,
        format!("{body}\n[chat_operations]\n\"text.proof\"='校对'\n"),
    )
    .unwrap();
    let cap = capability::load(&dir).unwrap();
    capability::install(&pool, &cap).await.unwrap();
    capability::set_enabled(&pool, "proofreader", true)
        .await
        .unwrap();
    capability::set_person(&pool, &a.person_id, "proofreader", true)
        .await
        .unwrap();
    let params = json!({"capability":"proofreader","operation":"text.proof","text":"test"});
    assert!(execute("capability.propose", &params, &ctx).await.is_err());
    for p in &cap.manifest.permissions {
        capability::grant(&pool, &cap, p, "user").await.unwrap()
    }
    assert_eq!(
        execute("capability.list", &json!({}), &ctx)
            .await
            .unwrap()
            .result["operations"][0]["operation"],
        "text.proof"
    );
    assert!(execute("capability.propose", &params, &other)
        .await
        .is_err());
    let r = execute("capability.propose", &params, &ctx).await.unwrap();
    let tid = r.result["task_id"].as_str().unwrap();
    assert_eq!(task::show(&pool, tid).await.unwrap().state, "Planned");
    assert!(!ws.join("staging/tasks").join(tid).exists());
    assert_eq!(task::run(&pool, &ws, tid).await.unwrap(), "ReviewRequired");
    task::accept(&pool, tid).await.unwrap();
    assert_eq!(task::show(&pool, tid).await.unwrap().state, "Completed");
    let r = execute("capability.propose", &params, &ctx).await.unwrap();
    std::fs::write(&cap.entry_path, "#!/bin/sh\nexit 0\n").unwrap();
    let tid = r.result["task_id"].as_str().unwrap();
    assert_eq!(task::run(&pool, &ws, tid).await.unwrap(), "Failed");
    assert!(task::show(&pool, tid)
        .await
        .unwrap()
        .stop_reason
        .unwrap()
        .contains("已变化"));
    capability::uninstall(&pool, "proofreader").await.unwrap();
    assert_eq!(
        execute("capability.list", &json!({}), &ctx)
            .await
            .unwrap()
            .result["operations"],
        json!([])
    );
}

#[test]
fn manifest_pipeline_declares_stage_order_and_rejects_unknown_operations() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("extensions");
    std::fs::create_dir_all(&dir).unwrap();
    let cap = fixture(&dir, "lesson", 1);
    let manifest = cap.join("capability.toml");
    let body = std::fs::read_to_string(&manifest).unwrap();

    // 合法的流水线声明要装得上，阶段顺序与人工门按清单读出。
    std::fs::write(
        &manifest,
        format!(
            "{body}\n[pipelines.\"doc-flow\"]\nstages = [\n  {{ id = \"propose\", operation = \"document.propose\", review = true }},\n]\n"
        ),
    )
    .unwrap();
    let installed = capability::load(&cap).unwrap();
    let pipeline = &installed.manifest.pipelines["doc-flow"];
    assert_eq!(pipeline.stages.len(), 1);
    assert_eq!(pipeline.stages[0].id, "propose");
    assert!(pipeline.stages[0].review);

    // 阶段引用未声明的操作要拒绝：宿主不为能力方猜流程。
    std::fs::write(
        &manifest,
        format!(
            "{body}\n[pipelines.\"doc-flow\"]\nstages = [\n  {{ id = \"propose\", operation = \"document.unknown\" }},\n]\n"
        ),
    )
    .unwrap();
    let err = capability::load(&cap).unwrap_err().to_string();
    assert!(err.contains("未声明的操作"), "{err}");

    // 阶段名非法要拒绝。
    std::fs::write(
        &manifest,
        format!(
            "{body}\n[pipelines.\"doc-flow\"]\nstages = [\n  {{ id = \"Propose\", operation = \"document.propose\" }},\n]\n"
        ),
    )
    .unwrap();
    let err = capability::load(&cap).unwrap_err().to_string();
    assert!(err.contains("阶段名"), "{err}");
}

#[tokio::test]
async fn external_submission_key_is_unique_across_tasks() {
    use aip::app::{
        self,
        task::{self, StepSpec},
    };
    let temp = tempfile::tempdir().unwrap();
    let ws = temp.path().join("ws");
    app::workspace::init(&ws, false).await.unwrap();
    let pool = app::open_workspace(&ws).await.unwrap();
    let pid = app::person::create(&pool, &ws.join("people"), "Alice", "demo")
        .await
        .unwrap()
        .person_id;
    let dir = fixture(temp.path(), "demo", 1);
    let path = dir.join("capability.toml");
    let mut body = std::fs::read_to_string(&path).unwrap();
    body.push_str(
        r#"
[operation_specs."document.propose"]
external="publish"
"#,
    );
    std::fs::write(path, body).unwrap();
    let cap = capability::load(&dir).unwrap();
    capability::install(&pool, &cap).await.unwrap();
    for perm in &cap.manifest.permissions {
        capability::grant(&pool, &cap, perm, "tester")
            .await
            .unwrap();
    }
    capability::set_enabled(&pool, "demo", true).await.unwrap();
    capability::set_person(&pool, &pid, "demo", true)
        .await
        .unwrap();
    for intent in ["first", "second"] {
        let request = json!({"protocol":1,"operation":"document.propose","inputs":[],"output_dir":"out","options":{"confirmation":{"intent_id":intent,"idempotency_key":"same"}}});
        let tid = task::create(
            &pool,
            &pid,
            intent,
            "test",
            &[
                StepSpec {
                    kind: "tool".into(),
                    name: Some("demo".into()),
                    content: Some(request.to_string()),
                },
                StepSpec {
                    kind: "deliver".into(),
                    name: None,
                    content: None,
                },
            ],
        )
        .await
        .unwrap();
        let state = task::run(&pool, &ws, &tid).await.unwrap();
        if intent == "first" {
            assert_eq!(state, "Completed");
        } else {
            assert_eq!(state, "Failed");
        }
    }
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM capability_invocations WHERE effect_key IS NOT NULL"
        )
        .fetch_one(&pool)
        .await
        .unwrap(),
        1
    );
}

#[tokio::test]
async fn real_article_form_holds_review_when_aid_is_available() {
    use aip::app::{self, adapt};
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../aid");
    if !dir.join("capability.toml").exists() {
        return;
    }
    let temp = tempfile::tempdir().unwrap();
    let ws = temp.path().join("ws");
    app::workspace::init(&ws, false).await.unwrap();
    let pool = app::open_workspace(&ws).await.unwrap();
    let pid = app::person::create(&pool, &ws.join("people"), "Alice", "demo")
        .await
        .unwrap()
        .person_id;
    let cap = capability::load(&dir).unwrap();
    capability::install(&pool, &cap).await.unwrap();
    for perm in &cap.manifest.permissions {
        capability::grant(&pool, &cap, perm, "tester")
            .await
            .unwrap();
    }
    capability::set_enabled(&pool, "aid", true).await.unwrap();
    capability::set_person(&pool, &pid, "aid", true)
        .await
        .unwrap();
    let doc = temp.path().join("source.md");
    std::fs::write(&doc, "# 示例文章\n\n正文。").unwrap();
    let (tid, state) = adapt::create_article_task(
        &pool,
        &ws,
        &pid,
        "wechat",
        Some("测试"),
        &[adapt::ArticleInput::Document(&doc)],
    )
    .await
    .unwrap();
    assert_eq!(
        state,
        "ReviewRequired",
        "{:?}",
        app::task::show(&pool, &tid).await.unwrap().stop_reason
    );
}

#[test]
fn narration_layout_is_declared_and_bounded() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let manifest = root.join("capability.toml");
    let entry = root.join("run");
    std::fs::write(&entry, "#!/bin/sh\nexit 1").unwrap();
    std::fs::set_permissions(&entry, std::fs::Permissions::from_mode(0o755)).unwrap();
    let base = r#"id="lesson"
version="1.0.0"
protocol=1
entry="run"
operations=["lesson.render"]
permissions=["input.read","output.write"]
[operation_specs."lesson.render"]
external="none"
review=true
narrated_source="lesson_source"
input_kinds=["document","portrait","*voice"]
"#;
    let layout = r#"narration_layout={items="/course/chapters",text="/content/narration",document="lesson.json"}"#;
    let valid = format!("{base}{layout}");
    std::fs::write(&manifest, &valid).unwrap();
    let plugin = capability::load(root).unwrap();
    let spec = &plugin.manifest.operation_specs["lesson.render"];
    let mapping = spec.narration_layout.as_ref().unwrap();
    let doc = json!({"course":{"chapters":[{"content":{"narration":"一"}},{"content":{"narration":"二"}}]}});
    assert_eq!(mapping.extract(&doc).unwrap(), ["一", "二"]);
    assert!(mapping
        .extract(&json!({"course":{"chapters":[{}]}}))
        .is_none());
    for invalid in [
        valid.replace("lesson.json", "../lesson.json"),
        valid.replace("portrait", "unregistered"),
        valid.replace("portrait\"", "portrait\",\"portrait\""),
        valid.replace("/course/chapters", "/course/../data"),
    ] {
        std::fs::write(&manifest, invalid).unwrap();
        assert!(capability::load(root).is_err());
    }
    std::fs::write(
        &manifest,
        base.replace("portrait", "logo\",\"intro\",\"outro"),
    )
    .unwrap();
    let legacy = capability::load(root).unwrap();
    assert!(legacy.manifest.operation_specs["lesson.render"]
        .narration_layout
        .is_none());
}
