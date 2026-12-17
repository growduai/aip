//! SecretStore 端口（detailed-design §12.4）：密钥只进 OS 凭据库；
//! 绝不提供文件回退。凭据值只能经本端口在调用时读取，不落日志。

#[derive(Debug, thiserror::Error)]
pub enum SecretError {
    #[error("OS 凭据库不可用：{0}")]
    Unavailable(String),
    #[error("凭据未配置：{0}")]
    NotFound(String),
}

pub trait SecretStore: Send + Sync {
    fn get(&self, cred_ref: &str) -> Result<String, SecretError>;
}
