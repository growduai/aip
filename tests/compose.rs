use aip::{app, config::ModelProfile};

#[tokio::test]
async fn compose_binds_source_person_and_model_and_consumes_once() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    app::workspace::init(root, false).await.unwrap();
    let pool = app::open_workspace(root).await.unwrap();
    for name in ["Teacher", "Other"] {
        app::person::create(&pool, &root.join("people"), name, "private bio")
            .await
            .unwrap();
    }
    let mut profile = ModelProfile {
        id: "fixture".into(),
        provider: "mock".into(),
        model: "offline".into(),
        endpoint: None,
        api_key: None,
        extra_json: None,
        capabilities: vec!["chat".into()],
    };
    app::model::upsert(&pool, &profile).await.unwrap();
    let src = root.join("lesson.txt");
    let dest = root.join("body.md");
    std::fs::write(&src, "测试正文").unwrap();
    let call = |name: &'static str, token| {
        app::compose::compose(&pool, name, "fixture", &src, &dest, token)
    };
    let preview = call("Teacher", None).await.unwrap();
    assert!(!dest.exists());
    assert!(!preview.to_string().contains("测试正文"));
    let id = Some(preview["approval"]["approval_id"].as_str().unwrap());
    assert!(call("Other", id).await.is_err());
    std::fs::write(&src, "changed").unwrap();
    assert!(call("Teacher", id).await.is_err());
    std::fs::write(&src, "测试正文").unwrap();
    profile.model = "changed".into();
    app::model::upsert(&pool, &profile).await.unwrap();
    assert!(call("Teacher", id).await.is_err());
    assert!(!dest.exists());
    profile.model = "offline".into();
    app::model::upsert(&pool, &profile).await.unwrap();
    call("Teacher", id).await.unwrap();
    assert_eq!(
        std::fs::read_to_string(&dest).unwrap(),
        "[mock] echo: 测试正文"
    );
    std::fs::rename(&dest, root.join("first.md")).unwrap();
    assert!(call("Teacher", id).await.is_err());
    assert!(!dest.exists());
    pool.close().await;
}
