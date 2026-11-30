//! 备份与恢复。
//!
//! 依据 `v-people-single-machine-architecture-v1.2.md` §10：
//! 备份包是一个 zip（`vpeople-backup.zip`），里面装着
//! `manifest.json`、`database/vpeople.sqlite`、`assets/`、`config/`
//! 与 `checksums.sha256`。
//!
//! 三条要点：
//!
//! 1. **备份用 SQLite 一致性备份机制**（`VACUUM INTO`），并对内容生成
//!    校验和。WAL 模式下直接拷 `.sqlite` 会丢 WAL 里的写入。
//! 2. **恢复不在运行时直接覆盖数据库**：先摊到 `data/restore-pending/`，
//!    下次启动时再应用。
//! 3. **校验在摊开之前做完**：格式不对、校验和对不上，一律不摊。
//!    「恢复成功」的假象比恢复失败更糟——用户以为数据回来了，
//!    其实回来的是一份坏的。

use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::error::StorageError;
use crate::sqlite::open_database;

/// 备份操作失败。
#[derive(Debug, thiserror::Error)]
pub enum BackupError {
    /// 找不到这个备份。
    #[error("找不到备份：{0}")]
    NotFound(String),

    /// 备份清单坏了。
    #[error("备份清单不合法：{0}")]
    InvalidManifest(String),

    /// 备份包不是有效的 zip，或里面缺必要的东西。
    #[error("备份包不合法：{0}")]
    InvalidPackage(String),

    /// 校验和对不上：内容与建包时不一样。
    #[error("备份内容校验不通过：{0}")]
    ChecksumMismatch(String),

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

    /// 存储层错误。
    #[error("存储层错误：{0}")]
    Storage(#[from] StorageError),

    /// 文件系统错误。
    #[error("文件系统错误：{0}")]
    Io(#[from] std::io::Error),

    /// 数据库错误。
    #[error("数据库错误：{0}")]
    Database(#[from] rusqlite::Error),

    /// 压缩包错误。
    #[error("压缩包错误：{0}")]
    Zip(#[from] zip::result::ZipError),
}

/// 一份备份的说明。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupInfo {
    /// 备份标识（也是文件名去掉 .zip）。
    pub backup_id: String,
    /// 创建时刻。
    pub created_at: String,
    /// 备份时的 schema 版本。
    pub schema_version: i64,
    /// 数据库快照的字节数。
    pub database_bytes: u64,
    /// 资产与配置的字节数。
    pub asset_bytes: u64,
    /// 备份包的绝对路径。
    pub path: String,
}

/// 备份包内的路径约定。
const 数据库路径: &str = "database/vpeople.sqlite";
const 清单路径: &str = "manifest.json";
const 校验和路径: &str = "checksums.sha256";
const 资产前缀: &str = "assets/";
const 配置前缀: &str = "config/";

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

/// 备份包文件路径。
fn 备份文件(root: &Path, backup_id: &str) -> PathBuf {
    备份根(root).join(format!("{backup_id}.zip"))
}

/// 创建一份备份。
///
/// 备份包是一个 zip：数据库的一致快照、资产、配置、清单与校验和。
pub fn create_backup(root: &Path, conn: &Connection) -> Result<BackupInfo, BackupError> {
    let backup_id = 备份标识();
    let 文件路径 = 备份文件(root, &backup_id);
    std::fs::create_dir_all(备份根(root))?;

    let 文件 = std::fs::File::create(&文件路径)?;
    let mut 压缩包 = ZipWriter::new(文件);
    let 选项 = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    let mut 校验和: Vec<(String, String)> = Vec::new();
    let mut 资产字节 = 0u64;

    // 数据库：VACUUM INTO 造一致快照。
    // 直接拷 .sqlite 会丢 WAL 里的写入——那才是正在写的那部分。
    let 临时目录 = root.join("data").join("temp");
    std::fs::create_dir_all(&临时目录)?;
    let 临时库 = 临时目录.join(format!("{backup_id}.sqlite"));
    conn.execute("VACUUM INTO ?1", [临时库.to_string_lossy().to_string()])?;
    let 快照 = std::fs::read(&临时库)?;
    let _ = std::fs::remove_file(&临时库);

    压缩包.start_file(数据库路径, 选项)?;
    压缩包.write_all(&快照)?;
    校验和.push((数据库路径.to_string(), sha256_hex(&快照)));
    let 数据库字节 = 快照.len() as u64;

    // 资产与配置：整目录进包。
    for (前缀, 根) in [
        (资产前缀, root.join("data").join("assets")),
        (配置前缀, root.join("config")),
    ] {
        for (相对, 完整) in 收集文件(&根) {
            let 名称 = format!("{前缀}{相对}");
            let 字节 = std::fs::read(&完整)?;
            压缩包.start_file(&名称, 选项)?;
            压缩包.write_all(&字节)?;
            校验和.push((名称, sha256_hex(&字节)));
            资产字节 += 字节.len() as u64;
        }
    }

    let schema_version = crate::sqlite::current_schema_version(conn)?;
    let 信息 = BackupInfo {
        backup_id: backup_id.clone(),
        created_at: chrono::Utc::now().to_rfc3339(),
        schema_version,
        database_bytes: 数据库字节,
        asset_bytes: 资产字节,
        path: 文件路径.to_string_lossy().to_string(),
    };

    // 清单与校验和放在最后：清单要等内容大小定了才有意义。
    let 清单 = serde_json::to_vec_pretty(&信息).map_err(|错误| {
        BackupError::InvalidManifest(format!("备份清单序列化失败：{错误}"))
    })?;
    压缩包.start_file(清单路径, 选项)?;
    压缩包.write_all(&清单)?;

    let 校验和文本 = 校验和
        .iter()
        .map(|(路径, 摘要)| format!("{摘要}  {路径}\n"))
        .collect::<String>();
    压缩包.start_file(校验和路径, 选项)?;
    压缩包.write_all(校验和文本.as_bytes())?;

    压缩包.finish()?;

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
        let 路径 = 项.path();
        if 路径.extension().and_then(|e| e.to_str()) != Some("zip") {
            continue;
        }
        // 清单在包里：读一次就知道这份备份是什么。
        match 读清单(&路径) {
            Ok(信息) => 列表.push(信息),
            // 读不出来的不是备份：跳过，不让一个坏文件挡住整个列表。
            Err(_) => continue,
        }
    }

    列表.sort_by(|左, 右| 右.created_at.cmp(&左.created_at));
    Ok(列表)
}

/// 把某个备份摊到待恢复区。
///
/// **摊之前先校验**：格式不对、校验和对不上，一律不摊。
pub fn stage_restore(root: &Path, backup_id: &str) -> Result<(), BackupError> {
    let 文件路径 = 备份文件(root, backup_id);
    if !文件路径.exists() {
        return Err(BackupError::NotFound(backup_id.to_string()));
    }

    let 字节 = std::fs::read(&文件路径)?;
    let mut 压缩包 = ZipArchive::new(Cursor::new(字节))
        .map_err(|错误| BackupError::InvalidPackage(format!("不是有效的备份包：{错误}")))?;

    // 清单与校验和必须在包里。
    let 清单字节 = 读条目(&mut 压缩包, 清单路径)?;
    let 清单: BackupInfo = serde_json::from_slice(&清单字节)
        .map_err(|错误| BackupError::InvalidManifest(format!("备份清单不合法：{错误}")))?;

    // schema 兼容：备份来自更新版本时，恢复进去当前应用也读不懂那份库
    // （`v-people-single-machine-architecture-v1.2.md` §10.2 第 2 步）。
    let 应用版本 = crate::sqlite::migrations()
        .last()
        .map(|迁移| 迁移.version)
        .unwrap_or(0);
    if 清单.schema_version > 应用版本 {
        return Err(BackupError::IncompatibleSchema {
            backup_version: 清单.schema_version,
            app_version: 应用版本,
        });
    }

    let 校验和字节 = 读条目(&mut 压缩包, 校验和路径)?;
    let 校验和文本 = String::from_utf8(校验和字节)
        .map_err(|_| BackupError::InvalidPackage("校验和清单不是 UTF-8 文本".into()))?;

    // 逐个文件核对校验和。
    核对校验和(&mut 压缩包, &校验和文本)?;

    let 待恢复 = 待恢复区(root);
    if 待恢复.exists() {
        std::fs::remove_dir_all(&待恢复)?;
    }
    std::fs::create_dir_all(&待恢复)?;

    // 解到待恢复区。压缩包里的路径原样落盘。
    for 序号 in 0..压缩包.len() {
        let mut 条目 = 压缩包
            .by_index(序号)
            .map_err(|错误| BackupError::InvalidPackage(format!("读取备份条目失败：{错误}")))?;
        let 名称 = 条目
            .name()
            .map_err(|错误| BackupError::InvalidPackage(format!("读取备份条目名失败：{错误}")))?
            .to_string();
        if 条目.is_dir() {
            std::fs::create_dir_all(待恢复.join(&名称))?;
            continue;
        }
        let 目标 = 待恢复.join(&名称);
        if let Some(父) = 目标.parent() {
            std::fs::create_dir_all(父)?;
        }
        let mut 内容 = Vec::new();
        条目.read_to_end(&mut 内容)?;
        std::fs::write(&目标, &内容)?;
    }

    std::fs::write(待恢复.join("备份标识"), backup_id.as_bytes())?;
    Ok(())
}

/// 恢复的结果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct 恢复结果 {
    /// 被应用的备份标识。
    pub backup_id: String,
    /// 引用完整性检查中缺失的文件。
    ///
    /// 空数组表示引用都完整。缺文件说明「恢复成功」并不完全——
    /// 库里的产物指向的文件没回来，得让人知道。
    pub 缺失文件: Vec<String>,
}

/// 应用待恢复的备份。
///
/// 启动时调用：把待恢复区里的内容搬回实例目录，
/// 然后清掉待恢复区。返回被应用的备份标识与引用完整性检查的结果。
pub fn apply_pending_restore(root: &Path) -> Result<Option<恢复结果>, BackupError> {
    let 待恢复 = 待恢复区(root);
    if !待恢复.exists() {
        return Ok(None);
    }

    let 备份标识 = std::fs::read_to_string(待恢复.join("备份标识"))
        .map_err(|错误| BackupError::InvalidManifest(format!("待恢复区缺少备份标识：{错误}")))?
        .trim()
        .to_string();

    // 数据库：换回原位。SQLite 在 WAL 模式下还有 `-wal` 与 `-shm`，
    // 换文件时一并清掉，免得旧的 WAL 跟新库对不上。
    let 数据库 = root.join("data").join("vpeople.sqlite");
    let 快照 = 待恢复.join(数据库路径);
    if !快照.exists() {
        return Err(BackupError::InvalidPackage(
            "待恢复区里没有数据库快照".into(),
        ));
    }
    std::fs::copy(&快照, &数据库)?;
    for 残留 in ["vpeople.sqlite-wal", "vpeople.sqlite-shm"] {
        let _ = std::fs::remove_file(root.join("data").join(残留));
    }

    // 资产与配置：整目录换回去。
    for (前缀, 目标) in [
        (资产前缀, root.join("data").join("assets")),
        (配置前缀, root.join("config")),
    ] {
        let 源 = 待恢复.join(前缀.trim_end_matches('/'));
        if !源.exists() {
            continue;
        }
        if 目标.exists() {
            std::fs::remove_dir_all(&目标)?;
        }
        拷贝目录(&源, &目标)?;
    }

    std::fs::remove_dir_all(&待恢复)?;

    // 第 5 步：检查文件引用完整性。
    // 库里的产物指向某个文件，那个文件得真的在。
    // 缺一个就是「恢复成功但数据不全」——比直接失败更坑。
    let 缺失文件 = 检查文件引用完整性(root)?;

    Ok(Some(恢复结果 {
        backup_id: 备份标识,
        缺失文件,
    }))
}

/// 检查恢复后库里的产物指向的文件是否都在。
///
/// 依据 `v-people-single-machine-architecture-v1.2.md` §10.2 第 5 步。
pub fn 检查文件引用完整性(root: &Path) -> Result<Vec<String>, BackupError> {
    let 数据库 = root.join("data").join("vpeople.sqlite");
    if !数据库.exists() {
        return Ok(Vec::new());
    }
    let conn = open_database(&数据库)?;
    let mut stmt = conn.prepare("SELECT path FROM artifacts")?;
    let 路径集: Vec<String> = stmt
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;

    let 缺失: Vec<String> = 路径集
        .into_iter()
        .filter(|路径| !std::path::Path::new(路径).exists())
        .collect();
    Ok(缺失)
}

/// 读一份备份的清单。
fn 读清单(路径: &Path) -> Result<BackupInfo, BackupError> {
    let 字节 = std::fs::read(路径)?;
    let mut 压缩包 = ZipArchive::new(Cursor::new(字节))
        .map_err(|错误| BackupError::InvalidPackage(format!("不是有效的备份包：{错误}")))?;
    let 清单 = 读条目(&mut 压缩包, 清单路径)?;
    serde_json::from_slice::<BackupInfo>(&清单)
        .map_err(|错误| BackupError::InvalidManifest(format!("备份清单不合法：{错误}")))
}

/// 读压缩包里的一个条目。
fn 读条目(压缩包: &mut ZipArchive<Cursor<Vec<u8>>>, 名字: &str) -> Result<Vec<u8>, BackupError> {
    let mut 条目 = 压缩包
        .by_name(名字)
        .map_err(|错误| BackupError::InvalidPackage(format!("备份包缺少 {名字}：{错误}")))?;
    let mut 内容 = Vec::new();
    条目.read_to_end(&mut 内容)?;
    Ok(内容)
}

/// 逐条核对校验和。
///
/// 格式是 `sha256sum` 那种：每行 `<十六进制摘要>  <包内路径>`。
fn 核对校验和(压缩包: &mut ZipArchive<Cursor<Vec<u8>>>, 文本: &str) -> Result<(), BackupError> {
    for (行号, 行) in 文本.lines().enumerate() {
        let 行 = 行.trim();
        if 行.is_empty() {
            continue;
        }
        let Some((摘要, 路径)) = 行.split_once("  ") else {
            return Err(BackupError::InvalidPackage(format!(
                "校验和清单第 {} 行格式不对：{行}",
                行号 + 1
            )));
        };
        let 内容 = 读条目(压缩包, 路径)?;
        let 实际 = sha256_hex(&内容);
        if 实际 != 摘要 {
            return Err(BackupError::ChecksumMismatch(format!(
                "{路径} 的校验和对不上（包里是 {实际}，清单写的是 {摘要}）"
            )));
        }
    }
    Ok(())
}

/// 内容的 sha256（十六进制）。
fn sha256_hex(内容: &[u8]) -> String {
    let digest = Sha256::digest(内容);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// 收集目录下的全部文件，返回（相对路径, 完整路径）。
fn 收集文件(根: &Path) -> Vec<(String, PathBuf)> {
    let mut 结果 = Vec::new();
    if !根.exists() {
        return 结果;
    }
    let mut 栈 = vec![根.to_path_buf()];
    while let Some(当前) = 栈.pop() {
        let Ok(项) = std::fs::read_dir(&当前) else {
            continue;
        };
        for 项 in 项.flatten() {
            let 路径 = 项.path();
            if 路径.is_dir() {
                栈.push(路径);
            } else if let Ok(相对) = 路径.strip_prefix(根) {
                结果.push((相对.to_string_lossy().replace('\\', "/"), 路径.clone()));
            }
        }
    }
    结果.sort_by(|左, 右| 左.0.cmp(&右.0));
    结果
}

/// 备份标识：按时刻生成，同一秒内也不重复。
///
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
    let mut 总数 = 0u64;
    if !源.exists() {
        return Ok(0);
    }
    std::fs::create_dir_all(目标)?;
    for 项 in std::fs::read_dir(源)? {
        let 项 = 项?;
        let 路径 = 项.path();
        let 名字 = 项.file_name();
        let 目标路径 = 目标.join(&名字);
        if 路径.is_dir() {
            总数 += 拷贝目录(&路径, &目标路径)?;
        } else {
            let 字节数 = 文件大小(&路径)?;
            std::fs::copy(&路径, &目标路径)?;
            总数 += 字节数;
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
    fn 校验和格式是_sha256sum_那种() {
        let 摘要 = sha256_hex(b"");
        assert_eq!(摘要.len(), 64, "sha256 是 32 字节的十六进制");
        assert!(摘要.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn 收集文件按相对路径排序() {
        let dir = tempfile::tempdir().expect("创建临时目录");
        std::fs::create_dir_all(dir.path().join("子目录")).expect("建子目录");
        std::fs::write(dir.path().join("子目录/b.txt"), "b").expect("写文件");
        std::fs::write(dir.path().join("a.txt"), "a").expect("写文件");

        let 文件 = 收集文件(dir.path());

        let 路径: Vec<&str> = 文件.iter().map(|(相对, _)| 相对.as_str()).collect();
        assert_eq!(路径, vec!["a.txt", "子目录/b.txt"]);
    }
}
