//! File staging journal. Only the owning transaction may publish the task.
use crate::error::Result;
use sqlx::{Sqlite, SqlitePool, Transaction};
use std::{
    fs::{self, File},
    path::{Path, PathBuf},
};
pub(super) struct Unit {
    pub tx: Transaction<'static, Sqlite>,
    marker: Option<(PathBuf, File)>,
}
impl Unit {
    pub fn plain(tx: Transaction<'static, Sqlite>) -> Self {
        Self { tx, marker: None }
    }
    pub fn stage(root: &Path, tid: &str, tx: Transaction<'static, Sqlite>) -> Result<Self> {
        let journal = root.join("staging/dispatch");
        fs::create_dir_all(&journal)?;
        let path = journal.join(tid);
        let file = tempfile::NamedTempFile::new_in(&journal)?;
        file.as_file().try_lock().map_err(std::io::Error::other)?;
        let lock = file.persist_noclobber(&path).map_err(|e| e.error)?;
        Ok(Self {
            tx,
            marker: Some((path, lock)),
        })
    }
    pub async fn commit(self) -> Result<()> {
        self.tx.commit().await?;
        if let Some((path, _lock)) = self.marker {
            let _ = fs::remove_file(path);
        }
        Ok(())
    }
}
pub async fn recover(root: &Path, pool: &SqlitePool) -> Result<()> {
    let journal = root.join("staging/dispatch");
    if !journal.try_exists()? {
        return Ok(());
    }
    for entry in fs::read_dir(&journal)? {
        let entry = entry?;
        let id = entry.file_name().to_string_lossy().into_owned();
        if uuid::Uuid::parse_str(&id).is_err() || !entry.file_type()?.is_file() {
            continue;
        }
        let Ok(file) = File::options().read(true).write(true).open(entry.path()) else {
            continue;
        };
        if file.try_lock().is_err() {
            continue;
        }
        let exists: i64 = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM tasks WHERE task_id=?)")
            .bind(&id)
            .fetch_one(pool)
            .await?;
        let staging = root.join("staging/tasks").join(&id);
        if exists == 0 && staging.try_exists()? {
            let quarantine = root.join("staging/aborted");
            fs::create_dir_all(&quarantine)?;
            fs::rename(staging, quarantine.join(&id))?;
        }
        fs::remove_file(entry.path())?;
    }
    Ok(())
}
