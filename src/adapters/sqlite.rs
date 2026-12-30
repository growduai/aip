//! SQLite 访问约定（detailed-design §4.3）：WAL、busy_timeout 5s、外键开启；
//! 迁移只追加不可修改。领域层不出现 sqlx 类型。

use std::path::Path;
use std::time::Duration;

use sqlx::{
    sqlite::{SqliteConnectOptions, SqliteJournalMode},
    SqlitePool,
};

use crate::error::Result;

pub async fn connect(path: &Path, create_if_missing: bool) -> Result<SqlitePool> {
    let mut opts = SqliteConnectOptions::new()
        .filename(path)
        .journal_mode(SqliteJournalMode::Wal)
        .busy_timeout(Duration::from_millis(5000))
        .foreign_keys(true);
    if create_if_missing {
        opts = opts.create_if_missing(true);
    }
    Ok(SqlitePool::connect_with(opts).await?)
}

pub async fn migrate(pool: &SqlitePool) -> Result<()> {
    sqlx::migrate!("../../migrations").run(pool).await?;
    Ok(())
}

/// 当前已应用的最大迁移版本；未迁移的库返回 0。
pub async fn schema_version(pool: &SqlitePool) -> Result<u32> {
    let row: (i64,) = sqlx::query_as("SELECT COALESCE(MAX(version), 0) FROM _sqlx_migrations")
        .fetch_one(pool)
        .await?;
    Ok(row.0 as u32)
}

pub async fn count(pool: &SqlitePool, table: &str) -> Result<u64> {
    // 表名来自代码常量，不来自用户输入；无需参数化
    assert!(
        table.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
        "bad table name"
    );
    let sql = format!("SELECT COUNT(*) FROM {table}");
    let row: (i64,) = sqlx::query_as(&sql).fetch_one(pool).await?;
    Ok(row.0 as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn connect_and_migrate_temp_db() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("t.sqlite");
        let pool = connect(&db, true).await.unwrap();
        migrate(&pool).await.unwrap();
        // 迁移数量随里程碑递增；断言只要求 ≥ 0001
        let v = schema_version(&pool).await.unwrap();
        assert!(v >= 1, "migrations not applied: v={v}");
        assert_eq!(count(&pool, "people").await.unwrap(), 0);
    }
}
