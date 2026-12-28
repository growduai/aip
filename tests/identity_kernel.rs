use aip::app::{self, capability, person, persona, timeline_ops};
use aip::core::timeline;
async fn setup() -> (tempfile::TempDir, sqlx::SqlitePool, String) {
    let ws = tempfile::tempdir().unwrap();
    app::workspace::init(ws.path(), false).await.unwrap();
    let pool = app::open_workspace(ws.path()).await.unwrap();
    let p = person::create(&pool, &ws.path().join("people"), "A", "")
        .await
        .unwrap();
    (ws, pool, p.person_id)
}

#[tokio::test]
async fn lifecycle_and_rollback() {
    let (ws, pool, id) = setup().await;
    let root = ws.path().join("people");
    let b = person::create(&pool, &root, "B", "").await.unwrap();
    for state in ["paused", "archived", "active"] {
        let p = person::update(&pool, &root, &id, Some("New"), Some("bio"), Some(state))
            .await
            .unwrap();
        assert_eq!(p.person_id, id);
        assert_eq!(
            person::get(&pool, &id).await.unwrap().lifecycle_state,
            state
        );
        assert_eq!(person::get(&pool, &id).await.unwrap().bio, "bio");
        assert_eq!(
            person::resolve(&pool, "New").await.is_ok(),
            state == "active"
        );
        assert_eq!(
            capability::ensure_person_loaded(&pool, &id, "aip.code")
                .await
                .is_ok(),
            state == "active"
        );
        assert_eq!(
            aip::services::conversation::create(&pool, &id, "mock", "test")
                .await
                .is_ok(),
            state == "active"
        );
        capability::ensure_person_loaded(&pool, &b.person_id, "aip.code")
            .await
            .unwrap();
    }
    sqlx::query("CREATE TRIGGER fail_bind BEFORE INSERT ON person_capabilities BEGIN SELECT RAISE(ABORT,'injected'); END").execute(&pool).await.unwrap();
    assert!(person::create(&pool, &root, "broken", "").await.is_err());
    assert_eq!(person::list(&pool).await.unwrap().len(), 2);
    assert_eq!(std::fs::read_dir(root).unwrap().count(), 2);
}

#[tokio::test]
async fn publication_history_and_snapshot() {
    let (ws, pool, id) = setup().await;
    let root = ws.path();
    let a = persona::edit(&pool, root, &id, "first").await.unwrap();
    persona::publish(&pool, &id, &a).await.unwrap();
    assert!(!persona::snapshot_matches(&pool, root, &id).await.unwrap());
    let cid = timeline::commit(&pool, root, &id, "main", "first", "user")
        .await
        .unwrap();
    assert!(persona::snapshot_matches(&pool, root, &id).await.unwrap());
    let b = persona::edit(&pool, root, &id, "second").await.unwrap();
    sqlx::query("CREATE TRIGGER fail_pub BEFORE UPDATE ON persona_revisions WHEN NEW.status='published' BEGIN SELECT RAISE(ABORT,'injected'); END").execute(&pool).await.unwrap();
    assert!(persona::publish(&pool, &id, &b).await.is_err());
    assert_eq!(
        persona::published_content(&pool, root, &id)
            .await
            .unwrap()
            .unwrap(),
        "first"
    );
    sqlx::query("DROP TRIGGER fail_pub")
        .execute(&pool)
        .await
        .unwrap();
    persona::publish(&pool, &id, &b).await.unwrap();
    assert!(persona::compare(&pool, root, &id, &a)
        .await
        .unwrap()
        .contains("+first"));
    let other = person::create(&pool, &root.join("people"), "B", "")
        .await
        .unwrap();
    assert!(persona::restore(&pool, root, &other.person_id, &a)
        .await
        .is_err());
    let new = persona::restore(&pool, root, &id, &a).await.unwrap();
    assert_ne!(new, a);
    assert_eq!(persona::list(&pool, &id).await.unwrap().len(), 3);
    persona::restore(&pool, root, &id, &b).await.unwrap();
    timeline::commit(&pool, root, &id, "main", "second", "user")
        .await
        .unwrap();
    timeline_ops::revert(&pool, root, &id, "main", &cid)
        .await
        .unwrap();
    assert_eq!(
        persona::published_content(&pool, root, &id)
            .await
            .unwrap()
            .unwrap(),
        "first"
    );
    assert!(persona::snapshot_matches(&pool, root, &id).await.unwrap());
}

#[tokio::test]
async fn projection_repair_and_tool_policy() {
    let (ws, pool, id) = setup().await;
    let root = ws.path();
    let p = person::get(&pool, &id).await.unwrap();
    std::fs::write(root.join("people").join(&id).join("person.json"), "{}").unwrap();
    for expected in [false, true] {
        let checks = app::doctor::run(&pool, root, Some(&id)).await.unwrap();
        assert_eq!(
            checks
                .iter()
                .find(|c| c.check == "person_projection")
                .unwrap()
                .ok,
            expected
        );
        person::write_projection(&root.join("people"), &p).unwrap();
    }
    let ctx = aip::services::tools::ToolCtx {
        pool: &pool,
        ws_root: root,
        person_id: &id,
    };
    for (cap, tool) in [
        ("aip.document", "knowledge.search"),
        ("aip.memory", "memory.propose"),
    ] {
        capability::set_person(&pool, &id, cap, false)
            .await
            .unwrap();
        let result = aip::services::tools::execute(tool, &serde_json::json!({}), &ctx).await;
        assert!(matches!(result, Err(aip::error::AipError::PolicyDenied(_))));
    }
}
