use crate::error::{AipError, Result};
use sqlx::SqlitePool;
pub struct LocalStore<'a> {
    pub pool: &'a SqlitePool,
    pub root: &'a std::path::Path,
}
#[async_trait::async_trait]
impl aip_ports::ObjectStore for LocalStore<'_> {
    type Error = AipError;
    async fn read(&self, key: &str) -> Result<Vec<u8>> {
        super::objects::read_object(self.root, key).await
    }
    async fn put(&self, bytes: &[u8], media: &str, origin: &str) -> Result<String> {
        super::objects::put_object(self.root, self.pool, bytes, media, origin).await
    }
}
pub struct Branches(pub SqlitePool);
#[async_trait::async_trait]
impl aip_ports::BranchRepository for Branches {
    type Error = AipError;
    async fn head(&self, person_id: &str, branch: &str) -> Result<Option<String>> {
        let r: Option<(String,)> =
            sqlx::query_as("SELECT head_commit_id FROM branches WHERE person_id=? AND name=?")
                .bind(person_id)
                .bind(branch)
                .fetch_optional(&self.0)
                .await?;
        Ok(r.map(|x| x.0))
    }
}
