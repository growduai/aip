//! 存储层错误类型。

use std::path::PathBuf;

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

    /// 实例目录已被另一个进程占用。
    ///
    /// 单机单实例的推论：同一个数据目录不能被两个应用实例同时打开
    /// （`v-people-single-machine-architecture-v1.2.md` §5.2）。
    #[error("实例目录已被另一个 v-people 实例占用：{0}")]
    InstanceLocked(PathBuf),
}
