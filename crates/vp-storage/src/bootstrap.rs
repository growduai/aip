//! 实例初始化。
//!
//! 依据 `docs/kernel.md` §11 与 `docs/v-people-single-machine-architecture-v1.2.md` §5：
//! 一个应用实例对应一个独立的数据目录，目录结构、数据库与首个数字人
//! 在启动时自动就绪。

use std::path::{Path, PathBuf};

use uuid::Uuid;
use vp_domain::ports::{PersonRepository, VPerson};

use crate::error::StorageError;
use crate::repository::SqlitePersonRepository;
use crate::sqlite::{apply_migrations, current_schema_version, open_database};

/// 资产目录下必须存在的子目录。
const ASSET_DIRECTORIES: &[&str] = &[
    "imports",
    "knowledge",
    "voices",
    "visuals",
    "images",
    "audio",
    "video",
    "artifacts",
];

/// 数据目录（`docs/kernel.md` §11）。
///
/// `works` 是平台自己的作品根：母稿树、导出的身份契约、期节目录都在里面。
pub const WORKS_DIRECTORY: &str = "works";

/// 数据目录下的其它子目录。
const DATA_DIRECTORIES: &[&str] = &["models", "backups", "logs", "temp", WORKS_DIRECTORY];

/// 初始化结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstanceInfo {
    /// 实例标识。首次启动生成，后续保持不变。
    pub instance_id: String,
    /// 本实例对应的数字人标识。
    pub person_id: String,
    pub display_name: String,
    /// 实例根目录。
    pub root: PathBuf,
    /// 当前数据库 schema 版本。
    pub schema_version: i64,
    /// 本次调用是否新建了数字人。
    pub person_created: bool,
}

/// 实例数据库文件路径。
///
/// 路径规则只在这里定义一次，组合根与内部实现共用。
pub fn database_path(root: &Path) -> PathBuf {
    root.join("data").join("vpeople.sqlite")
}

/// 确保实例目录、数据库与数字人齐备。
///
/// 幂等：重复调用不会重复创建目录、重复迁移或重复创建数字人。
pub fn ensure_instance(root: &Path, display_name: &str) -> Result<InstanceInfo, StorageError> {
    if display_name.trim().is_empty() {
        return Err(StorageError::InvalidData("数字人必须有显示名".into()));
    }

    ensure_directories(root)?;
    收紧权限(root);

    let db_path = database_path(root);
    let conn = open_database(&db_path)?;
    // 迁移失败要给恢复路径：数据在事务里回滚了，原库是好的，
    // 但用户得知道怎么回去（`docs/v-people-single-machine-architecture-v1.2.md` §10.3）。
    apply_migrations(&conn).map_err(|错误| 加上恢复指引(root, 错误))?;
    let schema_version = current_schema_version(&conn)?;

    let (instance_id, person_id) = read_or_create_identity(&conn)?;
    let display_name = read_or_create_display_name(&conn, display_name)?;

    let repo = SqlitePersonRepository::new(&conn);
    let person_created = ensure_person(&repo, &person_id, &display_name, &instance_id)?;

    Ok(InstanceInfo {
        instance_id,
        person_id,
        display_name,
        root: root.to_path_buf(),
        schema_version,
        person_created,
    })
}

/// 迁移失败时补上恢复路径。
///
/// 只处理迁移错误：别的错误跟恢复路径无关，原样带过去。
fn 加上恢复指引(root: &Path, 错误: StorageError) -> StorageError {
    match 错误 {
        StorageError::Migration { version, source } => {
            let 指引 = match crate::backup::list_backups(root)
                .ok()
                .and_then(|列表| 列表.into_iter().next())
            {
                Some(备份) => format!(
                    "数据已回滚，原库完好；升级前的备份在 {}，可以在设置页「备份恢复」里换回去。",
                    备份.path
                ),
                None => "数据已回滚，原库完好；这次没有自动备份，请另找途径恢复。".to_string(),
            };
            StorageError::MigrationFailed {
                version,
                source,
                recovery: 指引,
            }
        }
        其他 => 其他,
    }
}

/// 把实例目录的权限收紧到只有本人可访问。
///
/// `docs/v-people-single-machine-architecture-v1.2.md` §11：本地数据目录默认
/// 仅当前操作系统用户可访问。里面是知识、记忆、产物与备份——
/// 别人能读就等于数据泄露。
///
/// 收紧失败不拦着启动：权限不对是隐患，不该让应用起不来。
#[cfg(unix)]
fn 收紧权限(root: &Path) {
    use std::os::unix::fs::PermissionsExt;

    for 目录 in [root, &root.join("data"), &root.join("config")] {
        if 目录.exists() {
            let _ = std::fs::set_permissions(
                目录,
                std::fs::Permissions::from_mode(0o700),
            );
        }
    }
}

#[cfg(not(unix))]
fn 收紧权限(_root: &Path) {}

/// 创建实例的目录结构。
fn ensure_directories(root: &Path) -> Result<(), StorageError> {
    let data = root.join("data");
    std::fs::create_dir_all(&data)?;

    for name in ASSET_DIRECTORIES {
        std::fs::create_dir_all(data.join("assets").join(name))?;
    }
    for name in DATA_DIRECTORIES {
        std::fs::create_dir_all(data.join(name))?;
    }
    std::fs::create_dir_all(root.join("config"))?;
    Ok(())
}

/// 读取或生成实例标识与数字人标识。
fn read_or_create_identity(conn: &rusqlite::Connection) -> Result<(String, String), StorageError> {
    let existing_instance = read_meta(conn, "instance_id")?;
    let existing_person = read_meta(conn, "person_id")?;

    let instance_id = match existing_instance {
        Some(value) => value,
        None => {
            let value = Uuid::new_v4().to_string();
            write_meta(conn, "instance_id", &value)?;
            value
        }
    };
    let person_id = match existing_person {
        Some(value) => value,
        None => {
            let short: String = instance_id.chars().take(8).collect();
            let value = format!("v-people-{short}");
            write_meta(conn, "person_id", &value)?;
            value
        }
    };
    Ok((instance_id, person_id))
}

/// 读取或记录数字人显示名。已存在时保留原值。
fn read_or_create_display_name(
    conn: &rusqlite::Connection,
    display_name: &str,
) -> Result<String, StorageError> {
    match read_meta(conn, "display_name")? {
        Some(value) => Ok(value),
        None => {
            write_meta(conn, "display_name", display_name)?;
            Ok(display_name.to_string())
        }
    }
}

/// 首次启动时创建数字人；已存在则只更新可变字段。
fn ensure_person(
    repo: &SqlitePersonRepository<'_>,
    person_id: &str,
    display_name: &str,
    instance_id: &str,
) -> Result<bool, StorageError> {
    let existing = repo
        .get_person(person_id)
        .map_err(|e| StorageError::InvalidData(e.to_string()))?;

    let now = chrono::Utc::now();
    let created = existing.is_none();
    let person = match existing {
        Some(mut person) => {
            person.display_name = display_name.to_string();
            person.updated_at = now;
            person
        }
        None => VPerson {
            person_id: person_id.to_string(),
            display_name: display_name.to_string(),
            positioning: String::new(),
            instance_id: instance_id.to_string(),
            created_at: now,
            updated_at: now,
        },
    };

    repo.upsert_person(&person)
        .map_err(|e| StorageError::InvalidData(e.to_string()))?;
    Ok(created)
}

fn read_meta(conn: &rusqlite::Connection, key: &str) -> Result<Option<String>, StorageError> {
    let value: Option<String> = conn
        .query_row("SELECT value FROM app_meta WHERE key = ?1", [key], |row| {
            row.get(0)
        })
        .ok();
    Ok(value)
}

fn write_meta(conn: &rusqlite::Connection, key: &str, value: &str) -> Result<(), StorageError> {
    conn.execute(
        "INSERT INTO app_meta (key, value, updated_at)
         VALUES (?1, ?2, strftime('%Y-%m-%dT%H:%M:%fZ','now'))
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        rusqlite::params![key, value],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 不是迁移的错误原样带过去() {
        let 错误 = 加上恢复指引(
            Path::new("/tmp"),
            StorageError::InvalidData("别的毛病".into()),
        );

        assert!(
            matches!(错误, StorageError::InvalidData(_)),
            "别的错误不该被改写"
        );
    }

    #[test]
    fn 迁移失败时补上恢复路径() {
        let 临时 = std::env::temp_dir().join(format!("vp-bootstrap-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&临时).expect("建临时目录");

        let 错误 = 加上恢复指引(
            &临时,
            StorageError::Migration {
                version: 3,
                source: rusqlite::Error::InvalidQuery,
            },
        );
        let 文本 = 错误.to_string();

        assert!(文本.contains("回滚"), "要说清数据是好的：{文本}");
        assert!(文本.contains("备份"), "要说清恢复路径：{文本}");

        std::fs::remove_dir_all(&临时).ok();
    }
}
