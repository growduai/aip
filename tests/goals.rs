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
    assert!(stale.control(&pool, "resume").await.is_err());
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
    ] {
        let spec=serde_json::from_value(json!({"objective":"统计","targets":[{"operation":op,"kind":"document","json_keys":[key]}]})).unwrap();
        let mut next = goal::create(&pool, "Alice", spec, std::path::Path::new(&g.source))
            .await
            .unwrap();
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
        next.control(&pool, "resume").await.unwrap();
        next.run(&pool, dir.path()).await.unwrap();
        assert_eq!(next.status, "completed", "{:?}", next.reason);
    }
}
