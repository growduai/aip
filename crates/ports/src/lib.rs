//! 端口（detailed-design §2.1）：trait 与请求/结果 schema，含实现逻辑禁令。
//! SecretStore 端口随决策 D17 移除；如未来恢复凭据库方案再 reintroduce。

pub mod chat_model;
pub mod media;
