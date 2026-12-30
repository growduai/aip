//! 端口（detailed-design §2.1）：trait 与请求/结果 schema，含实现逻辑禁令。
//! SecretStore 端口随决策 D17 移除；如未来恢复凭据库方案再 reintroduce。

pub mod chat_model;
pub mod media;

#[async_trait::async_trait]
pub trait ObjectStore: Sync {
    type Error;
    async fn read(&self, key: &str) -> Result<Vec<u8>, Self::Error>;
    async fn put(&self, bytes: &[u8], media: &str, origin: &str) -> Result<String, Self::Error>;
}
#[async_trait::async_trait]
pub trait BranchRepository: Sync {
    type Error;
    async fn head(&self, person: &str, branch: &str) -> Result<Option<String>, Self::Error>;
}
