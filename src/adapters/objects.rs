//! 内容对象存储适配器（detailed-design §4.4 写入协议）：
//! staging 临时件 → fsync → rename 进 objects/<前2位>/<hash> → 目录 fsync →
//! 之后才允许写引用行。

use std::io::Write;
use std::path::{Path, PathBuf};

use sqlx::SqlitePool;

use crate::error::{AipError, Result};
use crate::ids;

pub fn objects_dir(root: &Path) -> PathBuf {
    root.join("objects")
}

fn object_path(root: &Path, hash: &str) -> PathBuf {
    objects_dir(root).join(&hash[0..2]).join(hash)
}

/// 写入对象并登记 SQLite 行；同哈希已存在时内容寻址天然幂等。
pub async fn put_object(
    root: &Path,
    pool: &SqlitePool,
    bytes: &[u8],
    media_type: &str,
    origin: &str,
) -> Result<String> {
    let hash = crate::ids::sha256_hex(bytes);
    let final_path = object_path(root, &hash);
    if !final_path.exists() {
        std::fs::create_dir_all(objects_dir(root).join(&hash[0..2]))?;
        let staging_dir = root.join("staging");
        std::fs::create_dir_all(&staging_dir)?;
        let staging = staging_dir.join(format!("tmp-{}", ids::new_id()));
        {
            let mut f = std::fs::File::create(&staging)?;
            f.write_all(bytes)?;
            f.sync_all()?;
        }
        std::fs::rename(&staging, &final_path)?;
        sync_dir(&objects_dir(root).join(&hash[0..2]))?;
    }
    let exists: Option<(String,)> =
        sqlx::query_as("SELECT object_hash FROM objects WHERE object_hash = ?")
            .bind(&hash)
            .fetch_optional(pool)
            .await?;
    if exists.is_none() {
        sqlx::query(
            "INSERT INTO objects (object_hash, size, media_type, origin, imported_at) \
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(&hash)
        .bind(bytes.len() as i64)
        .bind(media_type)
        .bind(origin)
        .bind(crate::ids::now_iso())
        .execute(pool)
        .await?;
    }
    Ok(hash)
}

/// 读取并校验哈希（重要路径读取，§4.4）。
pub async fn read_object(root: &Path, hash: &str) -> Result<Vec<u8>> {
    let path = object_path(root, hash);
    if !path.exists() {
        return Err(AipError::ObjectMissing(hash.to_string()));
    }
    let bytes = std::fs::read(&path)?;
    let actual = crate::ids::sha256_hex(&bytes);
    if actual != hash {
        return Err(AipError::ObjectCorrupt {
            hash: hash.to_string(),
            actual,
        });
    }
    Ok(bytes)
}

fn sync_dir(dir: &Path) -> std::io::Result<()> {
    // Windows 不允许对目录句柄 FlushFileBuffers；rename 的持久化由文件自身的 sync_all 保证。
    if cfg!(windows) {
        return Ok(());
    }
    std::fs::File::open(dir)?.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn put_is_idempotent_and_read_verifies_hash() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("t.sqlite");
        let pool = crate::adapters::sqlite::connect(&db, true).await.unwrap();
        crate::adapters::sqlite::migrate(&pool).await.unwrap();

        let bytes = b"hello aip";
        let h1 = put_object(dir.path(), &pool, bytes, "application/json", "test")
            .await
            .unwrap();
        let h2 = put_object(dir.path(), &pool, bytes, "application/json", "test")
            .await
            .unwrap();
        assert_eq!(h1, h2);
        assert!(object_path(dir.path(), &h1).exists());
        // 同对象只登记一行
        assert_eq!(
            crate::adapters::sqlite::count(&pool, "objects")
                .await
                .unwrap(),
            1
        );

        let back = read_object(dir.path(), &h1).await.unwrap();
        assert_eq!(back, bytes);

        // 篡改后必须报 E_OBJECT_CORRUPT
        std::fs::write(object_path(dir.path(), &h1), b"tampered").unwrap();
        let err = read_object(dir.path(), &h1).await.unwrap_err();
        assert_eq!(err.code(), "E_OBJECT_CORRUPT");
        pool.close().await;
    }
}
