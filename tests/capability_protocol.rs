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
    capability::install(&pool, &installed).await.unwrap();
    for permission in &installed.manifest.permissions {
        capability::grant(&pool, &installed, permission, "test-user")
            .await
            .unwrap();
    }
    capability::set_enabled(&pool, "lesson", true)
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
