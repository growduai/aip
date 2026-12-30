use aip::app::{self, goal};
use serde_json::json;
async fn setup() -> (tempfile::TempDir, sqlx::SqlitePool, goal::Goal) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    app::workspace::init(root, false).await.unwrap();
    let pool = app::open_workspace(root).await.unwrap();
    for name in ["Alice", "Bob"] {
        app::person::create(&pool, &root.join("people"), name, "")
            .await
            .unwrap();
    }
    let path = root.join("sample.txt");
    std::fs::write(&path, "hello world").unwrap();
    let spec=serde_json::from_value(json!({"objective":"count words","targets":[{"kind":"document","operation":"sample.count","json_keys":["chars"]}],"max_retries":1})).unwrap();
    let g = goal::create(&pool, "Alice", spec, &path).await.unwrap();
    (dir, pool, g)
}
#[tokio::test]
async fn control_and_isolation() {
    let (_dir, pool, mut g) = setup().await;
    assert!(goal::load(&pool, "Bob", &g.id).await.is_err());
    let mut stale = g.clone();
    g.control(&pool, "pause").await.unwrap();
    assert!(stale.control(&pool, "cancel").await.is_err());
    assert_eq!(stale.revision, 1);
    g.control(&pool, "resume").await.unwrap();
    g.control(&pool, "cancel").await.unwrap();
    assert!(g.control(&pool, "resume").await.is_err());
    assert_eq!(g.events(&pool).await.unwrap().len(), 4);
}

async fn install(root: &std::path::Path, pool: &sqlx::SqlitePool, pid: &str, id: &str) {
    use app::capability as cap;
    let dir = root.join("extensions").join(id);
    let spec = app::capability_kit::ScaffoldSpec {
        id: id.into(),
        name: "统计".into(),
        summary: String::new(),
        description: String::new(),
        language: "python".into(),
        operations: [("sample.count".to_string(), "统计".to_string())].into(),
        permissions: vec!["input.read".into(), "output.write".into()],
    };
    for (path, text) in app::capability_kit::scaffold(&spec).unwrap().files {
        let path = dir.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let text = if id == "broken" {
            text.replace("\"chars\"", "\"size\"")
        } else {
            text
        };
        std::fs::write(&path, text).unwrap();
        #[cfg(unix)]
        if path.extension().is_some_and(|s| s == "py") {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
    let c = cap::load(&dir).unwrap();
    cap::install(pool, &c).await.unwrap();
    for perm in &c.manifest.permissions {
        cap::grant(pool, &c, perm, "test").await.unwrap();
    }
    cap::set_enabled(pool, id, true).await.unwrap();
    cap::set_person(pool, pid, id, true).await.unwrap();
}
#[tokio::test]
async fn only_eligible_plans() {
    let (dir, pool, mut g) = setup().await;
    assert!(g.plan(&pool).await.is_err());
    install(dir.path(), &pool, &g.person_id, "counter").await;
    g.plan(&pool).await.unwrap();
    assert_eq!(g.plan[0].provider, "counter");
    assert!(g.plan[0].final_step);
}

#[tokio::test]
async fn dispatch_is_durable() {
    let (dir, pool, mut g) = setup().await;
    install(dir.path(), &pool, &g.person_id, "counter").await;
    g.step(&pool, dir.path()).await.unwrap();
    assert_eq!(g.status, "verifying", "{:?}", g.reason);
    let mut resumed = goal::load(&pool, "Alice", &g.id).await.unwrap();
    resumed.step(&pool, dir.path()).await.unwrap();
    assert_eq!(resumed.task_id, g.task_id);
    assert_eq!(resumed.actions, 1);
}

#[tokio::test]
async fn evidence_required() {
    for ok in [true, false] {
        let (dir, pool, mut g) = setup().await;
        if !ok {
            g.spec.targets[0].json_keys.push("missing".into());
        }
        install(dir.path(), &pool, &g.person_id, "counter").await;
        g.step(&pool, dir.path()).await.unwrap();
        g.verify(&pool, dir.path()).await.unwrap();
        assert_eq!(
            g.status,
            if ok { "completed" } else { "failed" },
            "{:?}",
            g.reason
        );
        assert_eq!(g.evidence.len(), usize::from(ok));
    }
}

#[tokio::test]
async fn bounded_replan() {
    let (dir, pool, mut g) = setup().await;
    for id in ["broken", "counter"] {
        install(dir.path(), &pool, &g.person_id, id).await;
    }
    g.spec.providers = vec!["broken".into(), "counter".into()];
    g.spec.targets.push(g.spec.targets[0].clone());
    g.run(&pool, dir.path()).await.unwrap();
    assert_eq!(g.status, "completed", "{:?}", g.reason);
    assert_eq!((g.actions, g.retries, g.evidence.len()), (3, 1, 2));
    assert_eq!(g.evidence[0]["provider"], "counter");
    g.run(&pool, dir.path()).await.unwrap();
    assert_eq!(g.actions, 3);
}
#[tokio::test]
async fn exhausted_and_changed_input() {
    let (dir, pool, mut g) = setup().await;
    install(dir.path(), &pool, &g.person_id, "broken").await;
    g.spec.max_retries = 0;
    g.run(&pool, dir.path()).await.unwrap();
    assert_eq!(g.status, "failed");
    assert!(g.step(&pool, dir.path()).await.is_err());
    let mut other = goal::create(
        &pool,
        "Alice",
        g.spec.clone(),
        std::path::Path::new(&g.source),
    )
    .await
    .unwrap();
    std::fs::write(&g.source, "different").unwrap();
    other.run(&pool, dir.path()).await.unwrap();
    assert_eq!(other.status, "blocked");
    assert_eq!(other.actions, 0);
}

#[tokio::test]
async fn experience_is_scoped_and_overridable() {
    let (dir, pool, mut g) = setup().await;
    for id in ["broken", "counter"] {
        install(dir.path(), &pool, &g.person_id, id).await;
    }
    g.run(&pool, dir.path()).await.unwrap();
    assert_eq!(g.actions, 2);
    assert_eq!(goal::experience(&pool, "Alice").await.unwrap().len(), 2);
    assert!(goal::experience(&pool, "Bob").await.unwrap().is_empty());
    let mut next = goal::create(
        &pool,
        "Alice",
        g.spec.clone(),
        std::path::Path::new(&g.source),
    )
    .await
    .unwrap();
    next.plan(&pool).await.unwrap();
    assert_eq!(next.plan[0].provider, "counter");
    next.spec.providers = vec!["broken".into(), "counter".into()];
    next.plan(&pool).await.unwrap();
    assert_eq!(next.plan[0].provider, "broken");
}

#[tokio::test]
async fn generated_candidate_needs_authorization() {
    use app::capability as cap;
    let (dir, pool, g) = setup().await;
    for (op, key) in [
        ("text.word_count", "words"),
        ("text.frequency", "frequency"),
        ("stats.unique_digits_maxlen", "unique"),
    ] {
        let spec=serde_json::from_value(json!({"objective":"统计","targets":[{"operation":op,"kind":"document","json_keys":[key]}]})).unwrap();
        let mut next = goal::create(&pool, "Alice", spec, std::path::Path::new(&g.source))
            .await
            .unwrap();
        if op == "stats.unique_digits_maxlen" {
            next.schedule(&pool, 3600, 1).await.unwrap();
        }
        next.run(&pool, dir.path()).await.unwrap();
        assert_eq!(next.status, "blocked");
        assert_eq!(
            next.candidates.len(),
            1,
            "{:?}",
            next.events(&pool).await.unwrap()
        );
        assert_eq!(next.actions, 0);
        let c = cap::load(std::path::Path::new(
            next.candidates[0]["path"].as_str().unwrap(),
        ))
        .unwrap();
        assert!(next.plan(&pool).await.is_err());
        cap::install(&pool, &c).await.unwrap();
        for perm in &c.manifest.permissions {
            cap::grant(&pool, &c, perm, "test").await.unwrap();
        }
        cap::set_enabled(&pool, &c.manifest.id, true).await.unwrap();
        cap::set_person(&pool, &next.person_id, &c.manifest.id, true)
            .await
            .unwrap();
        if op == "stats.unique_digits_maxlen" {
            goal::tick(&pool, dir.path(), "Alice").await.unwrap();
            assert_eq!(
                goal::load(&pool, "Alice", &next.id).await.unwrap().status,
                "completed"
            );
            continue;
        }
        next.control(&pool, "resume").await.unwrap();
        next.run(&pool, dir.path()).await.unwrap();
        assert_eq!(next.status, "completed", "{:?}", next.reason);
    }
}

#[tokio::test]
async fn finite_schedule_survives_restart() {
    let (dir, pool, mut g) = setup().await;
    install(dir.path(), &pool, &g.person_id, "counter").await;
    assert!(g.schedule(&pool, 0, 2).await.is_err());
    g.schedule(&pool, 1, 2).await.unwrap();
    let tick = || goal::tick(&pool, dir.path(), "Alice");
    assert_eq!(tick().await.unwrap()[0]["status"], "sleeping");
    let mut saved = goal::load(&pool, "Alice", &g.id).await.unwrap();
    assert!(saved.step(&pool, dir.path()).await.is_err());
    saved.control(&pool, "pause").await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    assert!(tick().await.unwrap().is_empty());
    saved.control(&pool, "resume").await.unwrap();
    assert_eq!(tick().await.unwrap()[0]["status"], "completed");
    assert!(tick().await.unwrap().is_empty());
    assert_eq!(
        saved
            .events(&pool)
            .await
            .unwrap()
            .iter()
            .filter(|e| e["event"] == "verified")
            .count(),
        2
    );
}

#[tokio::test]
async fn overdue_no_dispatch() {
    let (dir, pool, mut g) = setup().await;
    g.spec.deadline = Some(1);
    g.schedule(&pool, 1, 1).await.unwrap();
    let events = goal::tick(&pool, dir.path(), "Alice").await.unwrap();
    assert!(events[0]["reason"].as_str().unwrap().contains("截止"));
    let saved = goal::load(&pool, "Alice", &g.id).await.unwrap();
    assert_eq!(saved.actions, 0);
    assert_eq!(saved.status, "blocked");
}

#[tokio::test]
async fn authorization_is_rechecked_after_planning() {
    for change in [true, false] {
        let (dir, pool, mut g) = setup().await;
        install(dir.path(), &pool, &g.person_id, "counter").await;
        g.plan(&pool).await.unwrap();
        if change {
            std::fs::write(
                dir.path().join("extensions/counter/bin/counter.py"),
                "changed",
            )
            .unwrap();
        } else {
            app::capability::revoke(&pool, "counter", "input.read")
                .await
                .unwrap();
        }
        g.run(&pool, dir.path()).await.unwrap();
        assert_eq!(g.status, "blocked");
        assert_eq!(g.actions, 0);
    }
}

#[tokio::test]
async fn failed_provider_cools_down_and_recovers() {
    let (dir, pool, mut g) = setup().await;
    install(dir.path(), &pool, &g.person_id, "counter").await;
    g.spec.targets = vec![g.spec.targets[0].clone(); 3];
    g.run(&pool, dir.path()).await.unwrap();
    assert_eq!(g.status, "completed");
    sqlx::query("UPDATE capability_invocations SET state='failed', response_json=NULL")
        .execute(&pool)
        .await
        .unwrap();
    let cooling = || app::capability::cooling_down(&pool, &g.person_id, "counter", "sample.count");
    assert!(cooling().await.unwrap());
    assert!(
        !app::capability::cooling_down(&pool, "other", "counter", "sample.count")
            .await
            .unwrap()
    );
    let mut next = goal::create(
        &pool,
        "Alice",
        g.spec.clone(),
        std::path::Path::new(&g.source),
    )
    .await
    .unwrap();
    assert!(next.plan(&pool).await.is_err());
    sqlx::query("UPDATE capability_invocations SET updated_at=datetime('now','-61 seconds')")
        .execute(&pool)
        .await
        .unwrap();
    assert!(!cooling().await.unwrap());
    next.plan(&pool).await.unwrap();
}

#[tokio::test]
async fn worker_persists_cursor_and_bounds_dispatch() {
    let (dir, pool, mut g) = setup().await;
    install(dir.path(), &pool, &g.person_id, "counter").await;
    g.spec.targets.push(g.spec.targets[0].clone());
    let mut next = goal::create(
        &pool,
        "Alice",
        g.spec.clone(),
        std::path::Path::new(&g.source),
    )
    .await
    .unwrap();
    for job in [&mut g, &mut next] {
        job.schedule(&pool, 20, 1).await.unwrap();
    }
    for _ in 0..2 {
        assert_eq!(
            goal::poll(&pool, dir.path(), "Alice", 1)
                .await
                .unwrap()
                .len(),
            1
        );
    }
    for job in [g, next] {
        assert_eq!(
            goal::load(&pool, "Alice", &job.id).await.unwrap().actions,
            1
        );
    }
    assert_eq!(goal::health(&pool, "Alice").await.unwrap()["advanced"], 2);
    assert_eq!(goal::health(&pool, "Bob").await.unwrap()["polls"], 0);
}

#[tokio::test]
async fn stale_dispatch_rolls_back_task() {
    let (dir, pool, mut g) = setup().await;
    install(dir.path(), &pool, &g.person_id, "counter").await;
    g.plan(&pool).await.unwrap();
    let mut stale = g.clone();
    g.control(&pool, "pause").await.unwrap();
    assert!(stale.step(&pool, dir.path()).await.is_err());
    let reopened = app::open_workspace(dir.path()).await.unwrap();
    assert_eq!(
        std::fs::read_dir(dir.path().join("staging/aborted"))
            .unwrap()
            .count(),
        1
    );
    reopened.close().await;
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM tasks")
            .fetch_one(&pool)
            .await
            .unwrap(),
        0
    );
}

#[tokio::test]
async fn plan_adapts_before_dispatch() {
    let (dir, pool, mut g) = setup().await;
    for id in ["first", "second"] {
        install(dir.path(), &pool, &g.person_id, id).await;
    }
    g.plan(&pool).await.unwrap();
    assert_eq!(g.plan[0].provider, "first");
    app::capability::revoke(&pool, "first", "input.read")
        .await
        .unwrap();
    g.run(&pool, dir.path()).await.unwrap();
    assert_eq!(g.evidence[0]["provider"], "second");
    assert_eq!(g.actions, 1);
}

#[tokio::test]
async fn lessons_only_transfer_completed_procedures() {
    let (dir, pool, mut g) = setup().await;
    install(dir.path(), &pool, &g.person_id, "counter").await;
    assert!(goal::lessons(&pool, "Alice").await.unwrap().is_empty());
    g.run(&pool, dir.path()).await.unwrap();
    let lessons = goal::lessons(&pool, "Alice").await.unwrap();
    assert_eq!(lessons[0]["operations"], json!(["sample.count"]));
    assert_eq!(lessons[0]["source_goal"], g.id);
    assert!(goal::lessons(&pool, "Bob").await.unwrap().is_empty());
}

#[tokio::test]
async fn dependent_targets_use_verified_files() {
    let (dir, pool, g) = setup().await;
    install(dir.path(), &pool, &g.person_id, "counter").await;
    let mut spec = g.spec.clone();
    spec.targets.push(spec.targets[0].clone());
    spec.targets[1].input_from = Some(1);
    assert!(
        goal::create(&pool, "Alice", spec.clone(), g.source.as_ref())
            .await
            .is_err()
    );
    spec.targets[1].input_from = Some(0);
    let mut job = goal::create(&pool, "Alice", spec, g.source.as_ref())
        .await
        .unwrap();
    job.run(&pool, dir.path()).await.unwrap();
    assert_eq!(job.status, "completed");
    let read =
        |i: usize| std::fs::read_to_string(job.evidence[i]["path"].as_str().unwrap()).unwrap();
    let out: serde_json::Value = serde_json::from_str(&read(1)).unwrap();
    assert_eq!(out["chars"], read(0).chars().count() + 1); // scaffold appends a newline per input
}

#[tokio::test]
async fn scheduled_goal_detects_new_route_after_restart() {
    let (dir, pool, mut g) = setup().await;
    g.schedule(&pool, 60, 1).await.unwrap();
    let tick = || goal::tick(&pool, dir.path(), "Alice");
    assert_eq!(tick().await.unwrap()[0]["status"], "blocked");
    assert!(tick().await.unwrap().is_empty());
    install(dir.path(), &pool, &g.person_id, "counter").await;
    let reopened = app::open_workspace(dir.path()).await.unwrap();
    let events = goal::tick(&reopened, dir.path(), "Alice").await.unwrap();
    assert_eq!(events[0]["status"], "completed");
    assert!(tick().await.unwrap().is_empty());
    assert_eq!(goal::load(&pool, "Alice", &g.id).await.unwrap().actions, 1);
}

#[tokio::test]
async fn feedback_changes_future_procedures_once_per_goal() {
    let (dir, pool, mut g) = setup().await;
    assert!(g.feedback(&pool, true).await.is_err());
    install(dir.path(), &pool, &g.person_id, "counter").await;
    g.run(&pool, dir.path()).await.unwrap();
    g.feedback(&pool, false).await.unwrap();
    assert!(goal::lessons(&pool, "Alice").await.unwrap().is_empty());
    let mut saved = goal::load(&pool, "Alice", &g.id).await.unwrap();
    saved.feedback(&pool, true).await.unwrap();
    let rev = saved.revision;
    saved.feedback(&pool, true).await.unwrap();
    assert_eq!(saved.revision, rev);
    let mut second = goal::create(&pool, "Alice", g.spec.clone(), g.source.as_ref())
        .await
        .unwrap();
    second.run(&pool, dir.path()).await.unwrap();
    let lessons = goal::lessons(&pool, "Alice").await.unwrap();
    assert_eq!(lessons.len(), 1);
    assert_eq!(lessons[0]["feedback_score"], 1);
    assert_eq!(lessons[0]["verified_goals"], 2);
    assert_eq!(lessons[0]["quality"], 80);
    assert_eq!(lessons[0]["first_pass"], 2);
    assert_eq!(lessons[0]["rated"], 1);
    assert!(goal::lessons(&pool, "Bob").await.unwrap().is_empty());
}

#[test]
fn legacy_target_round_trip_omits_dependency() {
    let old = json!({"kind":"document","operation":null,"contains":[],"min_bytes":0,"json_keys":[],"options":null});
    let target: goal::Target = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(target.input_from, None);
    assert_eq!(serde_json::to_value(target).unwrap(), old);
}

#[tokio::test]
async fn conditional_input_selects_verified_alternative() {
    let (dir, pool, g) = setup().await;
    install(dir.path(), &pool, &g.person_id, "counter").await;
    let mut spec = g.spec.clone();
    spec.targets.push(spec.targets[0].clone());
    spec.targets[1].input_from = Some(0);
    spec.targets.push(serde_json::from_value(json!({"kind":"document","operation":"sample.count","input_from":0,"fallback":{"below_bytes":500,"from":1}})).unwrap());
    let mut job = goal::create(&pool, "Alice", spec.clone(), g.source.as_ref())
        .await
        .unwrap();
    job.run(&pool, dir.path()).await.unwrap();
    assert_eq!(job.status, "completed");
    let last = job
        .events(&pool)
        .await
        .unwrap()
        .into_iter()
        .filter(|e| e["event"] == "dispatched")
        .last()
        .unwrap();
    assert_eq!(
        last["data"]["detail"]["input_sha256"],
        job.evidence[1]["sha256"]
    );
    spec.targets[2].fallback.as_mut().unwrap().from = 2;
    assert!(goal::create(&pool, "Alice", spec, g.source.as_ref())
        .await
        .is_err());
}

#[tokio::test]
async fn completion_trigger_is_durable_and_acyclic() {
    let (dir, pool, mut g) = setup().await;
    install(dir.path(), &pool, &g.person_id, "counter").await;
    let mut child = goal::create(&pool, "Alice", g.spec.clone(), g.source.as_ref())
        .await
        .unwrap();
    child.after(&pool, &g.id).await.unwrap();
    assert!(g.after(&pool, &child.id).await.is_err());
    assert!(child.run(&pool, dir.path()).await.is_err());
    assert!(goal::tick(&pool, dir.path(), "Alice")
        .await
        .unwrap()
        .is_empty());
    g.run(&pool, dir.path()).await.unwrap();
    let reopened = app::open_workspace(dir.path()).await.unwrap();
    assert_eq!(
        goal::tick(&reopened, dir.path(), "Alice").await.unwrap()[0]["status"],
        "completed"
    );
    assert!(goal::tick(&pool, dir.path(), "Alice")
        .await
        .unwrap()
        .is_empty());
}

#[tokio::test]
async fn agenda_discovers_deadlines_without_dispatch() {
    let (_dir, pool, mut g) = setup().await;
    assert_eq!(
        goal::agenda(&pool, "Alice").await.unwrap()[0]["reason"],
        "unassigned"
    );
    let due = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
        + 3600;
    g.deadline(&pool, due).await.unwrap();
    assert!(g.deadline(&pool, due + 1).await.is_err());
    assert_eq!(
        goal::agenda(&pool, "Alice").await.unwrap()[0]["reason"],
        "due_soon"
    );
    assert!(goal::agenda(&pool, "Bob").await.unwrap().is_empty());
    assert_eq!(goal::load(&pool, "Alice", &g.id).await.unwrap().actions, 0);
}

#[tokio::test]
async fn preview_is_read_only_even_when_over_budget() {
    let (dir, pool, mut g) = setup().await;
    install(dir.path(), &pool, &g.person_id, "counter").await;
    g.spec.max_actions = 1;
    g.spec.targets.push(g.spec.targets[0].clone());
    let mut job = goal::create(&pool, "Alice", g.spec, g.source.as_ref())
        .await
        .unwrap();
    assert_eq!(job.preview(&pool).await.unwrap().len(), 2);
    assert!(job.plan(&pool).await.is_err());
    let saved = goal::load(&pool, "Alice", &job.id).await.unwrap();
    assert_eq!(saved.revision, 1);
    assert_eq!(saved.actions, 0);
    assert!(saved.plan.is_empty());
}
