//! 备份与恢复。
//!
//! 依据 `v-people-single-machine-architecture-v1.2.md` §12 的 P6：
//! 「可以完整备份并恢复到另一台机器」「应用升级不破坏用户数据」。
//!
//! 两条要点：
//!
//! 1. **备份用一致快照**。数据库跑在 WAL 模式，直接拷 `.sqlite`
//!    文件会丢掉还在 WAL 里的写入；这里用 `VACUUM INTO` 造一份
//!    完整快照。
//! 2. **恢复不在运行时直接覆盖**。应用开着数据库时把它换掉，
//!    连接会拿着旧的文件继续跑。恢复先摊到 `data/restore-pending/`，
//!    下次启动时再应用（见 `apply_pending_restore`）。

use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::error::StorageError;

/// 备份操作失败。
#[derive(Debug, thiserror::Error)]
pub enum BackupError {
    /// 找不到这个备份。
    #[error("找不到备份：{0}")]
    NotFound(String),

    /// 备份来自更新版本的 schema，当前应用读不了。
    ///
    /// 恢复进去当前应用也读不懂那份库，只能先升级应用
    /// （`v-people-single-machine-architecture-v1.2.md` §10.2 第 2 步）。
    #[error("这个备份来自更新版本（schema v{backup_version}），当前应用只认到 v{app_version}；先升级应用再恢复")]
    IncompatibleSchema {
        /// 备份里的 schema 版本。
        backup_version: i64,
        /// 当前应用支持的最新 schema 版本。
        app_version: i64,
    },

    /// 备份清单坏了。
    #[error("备份清单不合法：{0}")]
    InvalidManifest(String),

    /// 存储层错误。
    #[error("存储层错误：{0}")]
    Storage(#[from] StorageError),

    /// 文件系统错误。
    #[error("文件系统错误：{0}")]
    Io(#[from] std::io::Error),

    /// 数据库错误。
    #[error("数据库错误：{0}")]
    Database(#[from] rusqlite::Error),
}

/// 一份备份的说明。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupInfo {
    /// 备份标识（目录名）。
    pub backup_id: String,
    /// 创建时刻。
    pub created_at: String,
    /// 备份时的 schema 版本。
    pub schema_version: i64,
    /// 数据库快照的字节数。
    pub database_bytes: u64,
    /// 资产与配置的字节数。
    pub asset_bytes: u64,
    /// 备份目录的绝对路径。
    pub path: String,
}

/// 备份目录里的清单文件名。
const 清单文件名: &str = "manifest.json";

/// 备份目录里的数据库快照名。
const 数据库文件名: &str = "vpeople.sqlite";

/// 待恢复区的目录名。
const 待恢复目录名: &str = "restore-pending";

/// 备份根目录。
fn 备份根(root: &Path) -> PathBuf {
    root.join("data").join("backups")
}

/// 待恢复区。
fn 待恢复区(root: &Path) -> PathBuf {
    root.join("data").join(待恢复目录名)
}

/// 创建一份备份。
///
/// 备份含三样：数据库的一致快照、资产目录、配置目录。
pub fn create_backup(root: &Path, conn: &Connection) -> Result<BackupInfo, BackupError> {
    let backup_id = 备份标识();
    let 目录 = 备份根(root).join(&backup_id);
    std::fs::create_dir_all(&目录)?;

    // 数据库：VACUUM INTO 造一致快照，绕开 WAL 里的散账。
    let 快照 = 目录.join(数据库文件名);
    conn.execute("VACUUM INTO ?1", [快照.to_string_lossy().to_string()])?;
    let database_bytes = 文件大小(&快照)?;

    // 资产与配置：整目录拷过去。
    let mut asset_bytes = 0u64;
    asset_bytes += 拷贝目录(&root.join("data").join("assets"), &目录.join("assets"))?;
    asset_bytes += 拷贝目录(&root.join("config"), &目录.join("config"))?;

    let schema_version = crate::sqlite::current_schema_version(conn)?;
    let 信息 = BackupInfo {
        backup_id: backup_id.clone(),
        created_at: chrono::Utc::now().to_rfc3339(),
        schema_version,
        database_bytes,
        asset_bytes,
        path: 目录.to_string_lossy().to_string(),
    };

    std::fs::write(
        目录.join(清单文件名),
        serde_json::to_vec_pretty(&信息).map_err(|错误| BackupError::InvalidManifest(错误.to_string()))?,
    )?;

    Ok(信息)
}

/// 列出全部备份，按创建时间倒序。
pub fn list_backups(root: &Path) -> Result<Vec<BackupInfo>, BackupError> {
    let 根 = 备份根(root);
    if !根.exists() {
        return Ok(Vec::new());
    }

    let mut 列表 = Vec::new();
    for 项 in std::fs::read_dir(&根)? {
        let 项 = 项?;
        if !项.path().is_dir() {
            continue;
        }
        let 清单 = 项.path().join(清单文件名);
        if !清单.exists() {
            continue;
        }
        let 原文 = std::fs::read_to_string(&清单)?;
        let 信息: BackupInfo =
            serde_json::from_str(&原文).map_err(|错误| BackupError::InvalidManifest(错误.to_string()))?;
        列表.push(信息);
    }

    列表.sort_by(|左, 右| 右.created_at.cmp(&左.created_at));
    Ok(列表)
}

/// 把某个备份摊到待恢复区。
///
/// **不直接覆盖**正在使用的数据库：应用开着的时候换文件，
/// 连接会拿着旧文件继续跑。待恢复区里的内容下次启动时应用。
pub fn stage_restore(root: &Path, backup_id: &str) -> Result<(), BackupError> {
    let 备份目录 = 备份根(root).join(backup_id);
    if !备份目录.join(数据库文件名).exists() {
        return Err(BackupError::NotFound(backup_id.to_string()));
    }

    // schema 兼容性检查（`v-people-single-machine-architecture-v1.2.md` §10.2 第 2 步）：
    // 备份来自更新版本时，恢复进去当前应用也读不懂那份库。
    // 旧版本没事——恢复完启动时会自动把迁移补上。
    let 应用版本 = crate::sqlite::migrations()
        .last()
        .map(|迁移| 迁移.version)
        .unwrap_or(0);
    let 备份版本 = 读备份版本(&备份目录)?;
    检查兼容性(备份版本, 应用版本)?;

    let 待恢复 = 待恢复区(root);
    if 待恢复.exists() {
        std::fs::remove_dir_all(&待恢复)?;
    }
    std::fs::create_dir_all(&待恢复)?;

    // 数据库快照先拷到暂存位置，最后一步才搬到位。
    std::fs::copy(
        备份目录.join(数据库文件名),
        待恢复.join(数据库文件名),
    )?;
    for 子目录 in ["assets", "config"] {
        let 源 = 备份目录.join(子目录);
        if 源.exists() {
            拷贝目录(&源, &待恢复.join(子目录))?;
        }
    }
    std::fs::write(
        待恢复.join(清单文件名),
        backup_id.as_bytes(),
    )?;

    Ok(())
}

/// 应用待恢复的备份。
///
/// 启动时调用：把待恢复区里的内容搬回实例目录，
/// 然后清掉待恢复区。返回被应用的备份标识。
pub fn apply_pending_restore(root: &Path) -> Result<Option<String>, BackupError> {
    let 待恢复 = 待恢复区(root);
    if !待恢复.exists() {
        return Ok(None);
    }

    let 备份标识 = std::fs::read_to_string(待恢复.join(清单文件名))
        .map_err(|错误| BackupError::InvalidManifest(错误.to_string()))?
        .trim()
        .to_string();

    // 数据库：换回原位。SQLite 在 WAL 模式下还有 `-wal` 与 `-shm`，
    // 换文件时一并清掉，免得旧的 WAL 跟新库对不上。
    let 数据库 = root.join("data").join("vpeople.sqlite");
    std::fs::copy(待恢复.join(数据库文件名), &数据库)?;
    for 残留 in ["vpeople.sqlite-wal", "vpeople.sqlite-shm"] {
        let _ = std::fs::remove_file(root.join("data").join(残留));
    }

    // 资产与配置：整目录换回去。
    for 子目录 in ["assets", "config"] {
        let 源 = 待恢复.join(子目录);
        if !源.exists() {
            continue;
        }
        let 目标 = if 子目录 == "assets" {
            root.join("data").join("assets")
        } else {
            root.join("config")
        };
        if 目标.exists() {
            std::fs::remove_dir_all(&目标)?;
        }
        拷贝目录(&源, &目标)?;
    }

    std::fs::remove_dir_all(&待恢复)?;
    Ok(Some(备份标识))
}

/// 读备份清单里的 schema 版本。
fn 读备份版本(备份目录: &Path) -> Result<i64, BackupError> {
    let 原文 = std::fs::read_to_string(备份目录.join(清单文件名))?;
    let 信息: BackupInfo = serde_json::from_str(&原文)
        .map_err(|错误| BackupError::InvalidManifest(错误.to_string()))?;
    Ok(信息.schema_version)
}

/// 检查备份与当前应用的 schema 是否兼容。
///
/// 备份版本比应用新就恢复不了：那份库当前应用读不懂。
/// 等于或更旧都没问题——恢复完启动时会自动把迁移补上。
fn 检查兼容性(备份版本: i64, 应用版本: i64) -> Result<(), BackupError> {
    if 备份版本 > 应用版本 {
        return Err(BackupError::IncompatibleSchema {
            backup_version: 备份版本,
            app_version: 应用版本,
        });
    }
    Ok(())
}

/// 备份标识：按时刻生成，同一秒内也不重复。///
/// 带上亚秒位：同一秒里连建两份备份是常事，标识撞了
/// 后一份会把前一份盖掉。
fn 备份标识() -> String {
    let 现在 = chrono::Utc::now();
    format!(
        "backup-{}-{:09}",
        现在.format("%Y%m%d-%H%M%S"),
        现在.timestamp_subsec_nanos()
    )
}

/// 拷贝一个目录，返回拷贝的字节数。
fn 拷贝目录(源: &Path, 目标: &Path) -> Result<u64, BackupError> {
    if !源.exists() {
        return Ok(0);
    }
    std::fs::create_dir_all(目标)?;

    let mut 总数 = 0u64;
    for 项 in std::fs::read_dir(源)? {
        let 项 = 项?;
        let 路径 = 项.path();
        let 名字 = 项.file_name();
        let 目标路径 = 目标.join(&名字);
        if 路径.is_dir() {
            总数 += 拷贝目录(&路径, &目标路径)?;
        } else {
            总数 += 文件大小(&路径)?;
            std::fs::copy(&路径, &目标路径)?;
        }
    }
    Ok(总数)
}

/// 文件大小。
fn 文件大小(路径: &Path) -> Result<u64, BackupError> {
    Ok(std::fs::metadata(路径)?.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 比应用新的备份不兼容() {
        let 结果 = 检查兼容性(3, 2);

        match 结果 {
            Err(BackupError::IncompatibleSchema {
                backup_version,
                app_version,
            }) => {
                assert_eq!(backup_version, 3);
                assert_eq!(app_version, 2);
            }
            其他 => panic!("应当报版本不兼容，实际是：{其他:?}"),
        }
    }

    #[test]
    fn 同版本与旧版本都兼容() {
        assert!(检查兼容性(2, 2).is_ok(), "同版本当然兼容");
        assert!(检查兼容性(1, 2).is_ok(), "旧版本恢复后会自己迁移");
    }

    #[test]
    fn 兼容性检查不碰磁盘() {
        // 纯判断：给定版本号就能判，不该依赖任何文件。
        assert!(检查兼容性(1, 2).is_ok());
    }
}
