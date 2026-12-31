//! Exercise actual SQLx migrations including an interrupted update on a populated database.
use aip::adapters::sqlite;
use sqlx::migrate::Migrator;

#[tokio::test]
async fn prior_schemas_survive_failed_migration_and_retry() {
    for cutoff in [28, 32, 33, 34, 35, 36, 37, 40, 41, 42] {
        let dir = tempfile::tempdir().unwrap();
        let sql = dir.path().join("sql");
        std::fs::create_dir(&sql).unwrap();
        for entry in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/migrations")).unwrap()
        {
            let e = entry.unwrap();
            let name = e.file_name().to_string_lossy().to_string();
            if name.ends_with(".sql") && name[..4].parse::<i64>().unwrap() <= cutoff {
                std::fs::copy(e.path(), sql.join(name)).unwrap();
            }
        }
        let db = dir.path().join("upgrade.sqlite");
        let pool = sqlite::connect(&db, true).await.unwrap();
        Migrator::new(sql.as_path())
            .await
            .unwrap()
            .run(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO people(person_id,display_name,bio,lifecycle_state,current_branch,created_at,updated_at) VALUES('p','Alice','','active','main','one','one')").execute(&pool).await.unwrap();
        std::fs::write(
            sql.join("9999_failure.sql"),
            "UPDATE people SET display_name='wrong'; INSERT INTO missing_table VALUES(1);",
        )
        .unwrap();
        assert!(Migrator::new(sql.as_path())
            .await
            .unwrap()
            .run(&pool)
            .await
            .is_err());
        pool.close().await;
        let pool = sqlite::connect(&db, false).await.unwrap();
        assert_eq!(sqlite::schema_version(&pool).await.unwrap(), cutoff as u32);
        sqlite::migrate(&pool).await.unwrap();
        sqlite::migrate(&pool).await.unwrap();
        assert_eq!(
            sqlx::query_scalar::<_, String>("SELECT display_name FROM people WHERE person_id='p'")
                .fetch_one(&pool)
                .await
                .unwrap(),
            "Alice"
        );
        assert!(sqlx::query("PRAGMA foreign_key_check")
            .fetch_all(&pool)
            .await
            .unwrap()
            .is_empty());
        pool.close().await;
    }
}

#[test]
fn wire_v1_defaults_and_error_contract() {
    use aip::{app::capability::CapabilityResponse, error::AipError::*};
    for (e, code, exit) in [
        (Busy(String::new()), "E_BUSY", 6),
        (Conflict(String::new()), "E_CONFLICT", 7),
        (PolicyDenied(String::new()), "E_POLICY_DENIED", 4),
    ] {
        assert_eq!((e.code(), e.exit_code()), (code, exit));
    }
    let receipt:CapabilityResponse=serde_json::from_value(serde_json::json!({"protocol":1,"request_id":"legacy","ok":false,"error":{"code":"DECLINED","message":"no"},"future_field":42})).unwrap();
    assert!(receipt.artifacts.is_empty());
    assert!(!receipt.error.unwrap().retryable);
}
