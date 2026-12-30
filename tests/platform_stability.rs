use aip::app::{self, capability, person, pipeline};

#[tokio::test]
async fn many_people_and_extensions_remain_separate_on_reopen() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    app::workspace::init(root, false).await.unwrap();
    let pool = app::open_workspace(root).await.unwrap();
    let mut people = Vec::new();
    for i in 0..32 {
        let p = person::create(&pool, &root.join("people"), &format!("Person{i}"), "")
            .await
            .unwrap();
        people.push(p.person_id);
    }
    for i in 0..16 {
        let id = format!("fixture{i}");
        let dir = root.join("extensions").join(&id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("tool"), "placeholder").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(dir.join("tool"), std::fs::Permissions::from_mode(0o700))
                .unwrap();
        }
        std::fs::write(
            dir.join("capability.toml"),
            format!(
                r#"id="{id}"
version="1.0.0"
protocol=1
entry="tool"
operations=["convert"]
permissions=[]
[operation_specs.convert]
title="Convert"
[pipelines.demo]
stages=[{{id="one",operation="convert"}}]
"#
            ),
        )
        .unwrap();
        let cap = capability::load(&dir).unwrap();
        capability::install(&pool, &cap).await.unwrap();
        capability::set_enabled(&pool, &id, true).await.unwrap();
        for pid in [&people[i], &people[i + 16]] {
            capability::set_person(&pool, pid, &id, true).await.unwrap();
        }
    }
    pool.close().await;
    let rounds = std::env::var("AIP_STRESS_ROUNDS")
        .ok()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(2);
    for _ in 0..rounds {
        let pool = app::open_workspace(root).await.unwrap();
        futures_util::future::join_all(people.iter().enumerate().map(|(i, pid)| {
            let pool = &pool;
            async move {
                let choices = pipeline::available(pool, Some(pid)).await.unwrap();
                assert_eq!(choices.len(), 1);
                assert_eq!(choices[0].capability, format!("fixture{}", i % 16));
            }
        }))
        .await;
        assert_eq!(
            sqlx::query_scalar::<_, String>("PRAGMA integrity_check")
                .fetch_one(&pool)
                .await
                .unwrap(),
            "ok"
        );
        pool.close().await;
    }
}
