//! 存储层错误类型。

/// 存储操作失败。
#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("数据库操作失败：{0}")]
    Database(#[from] rusqlite::Error),

    #[error("数据库迁移失败（版本 {version}）：{source}")]
    Migration {
        version: i64,
        #[source]
        source: rusqlite::Error,
    },

    #[error("数据库文件不可用：{0}")]
    Io(#[from] std::io::Error),

    #[error("数据格式不合法：{0}")]
    InvalidData(String),
}
