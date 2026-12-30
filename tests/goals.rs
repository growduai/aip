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
