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

    /// 迁移失败，并带上恢复路径。
    ///
    /// 迁移在事务里跑，失败会回滚——**原数据库是好的**。
    /// 但「数据没事」这句话用户看不到，他要知道下一步做什么：
    /// 升级前的那份备份在哪儿，怎么用它回去
    /// （`docs/v-people-single-machine-architecture-v1.2.md` §10.3）。
    #[error("数据库迁移失败（版本 {version}）：{source}。{recovery}")]
    MigrationFailed {
        version: i64,
        #[source]
        source: rusqlite::Error,
        /// 恢复路径：用户下一步该做什么。
        recovery: String,
    },

    #[error("数据库文件不可用：{0}")]
    Io(#[from] std::io::Error),

    #[error("数据格式不合法：{0}")]
    InvalidData(String),

    /// 实例目录已被另一个进程占用。
    ///
    /// 单机单实例的推论：同一个数据目录不能被两个应用实例同时打开
    /// （`docs/v-people-single-machine-architecture-v1.2.md` §5.2）。
    #[error("实例目录已被另一个 v-people 实例占用：{0}")]
    InstanceLocked(PathBuf),
}
