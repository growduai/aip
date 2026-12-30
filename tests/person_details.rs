use aip::app::{
    self,
    person::{self, Details},
};
#[tokio::test]
async fn optional_details_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let people = root.join("people");
    app::workspace::init(root, false).await.unwrap();
    let pool = app::open_workspace(root).await.unwrap();
    let p = person::create(&pool, &people, "Ada", "").await.unwrap();
    assert_eq!(p.age, None);
    let d = Details {
        gender: Some("女".into()),
        birth_month: Some("2001-01".into()),
        age: None,
    };
    let updated = person::update_with_details(&pool, &people, &p.person_id, None, None, None, d)
        .await
        .unwrap();
    assert!(updated.age.unwrap() > 0);
    assert_eq!(
        person::list(&pool).await.unwrap()[0].gender.as_deref(),
        Some("女")
    );
    for month in ["2000-13", "9999-12", "2025-1", "invalid"] {
        assert!(person::update_with_details(
            &pool,
            &people,
            &p.person_id,
            None,
            None,
            None,
            Details {
                birth_month: Some(month.into()),
                ..Default::default()
            }
        )
        .await
        .is_err());
    }
    let saved = person::get(&pool, &p.person_id).await.unwrap();
    assert_eq!(saved.birth_month, updated.birth_month);
    let d = Details {
        gender: Some(String::new()),
        birth_month: Some(String::new()),
        age: Some("0".into()),
    };
    person::update_with_details(&pool, &people, &p.person_id, None, None, None, d)
        .await
        .unwrap();
    let saved = person::get(&pool, &p.person_id).await.unwrap();
    assert_eq!(
        (saved.gender, saved.birth_month, saved.age),
        (None, None, Some(0))
    );
}
