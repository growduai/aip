//! Goal runners share the maintenance lock and reserve one person and one process slot.
use crate::{
    error::{AipError, Result},
    ids,
};
use std::{
    fs::{File, OpenOptions, TryLockError},
    path::Path,
};
fn file(path: &Path) -> Result<File> {
    Ok(OpenOptions::new()
        .read(true)
        .write(true)
        .truncate(false)
        .create(true)
        .open(path)?)
}
fn busy(e: TryLockError) -> AipError {
    match e {
        TryLockError::WouldBlock => AipError::Busy("运行资源已占用".into()),
        TryLockError::Error(e) => e.into(),
    }
}
pub fn shared(root: &Path) -> Result<File> {
    let lock = file(&root.join(crate::core::workspace::LOCK_FILE))?;
    lock.try_lock_shared().map_err(busy)?;
    Ok(lock)
}
pub fn reserve(root: &Path, pid: &str) -> Result<(File, File)> {
    let dir = root.join("staging/leases");
    std::fs::create_dir_all(&dir)?;
    let person = file(&dir.join(ids::sha256_hex(pid.as_bytes())))?;
    person.try_lock().map_err(busy)?;
    for n in 0..4 {
        let slot = file(&dir.join(format!("slot-{n}")))?;
        match slot.try_lock() {
            Ok(()) => return Ok((person, slot)),
            Err(TryLockError::WouldBlock) => continue,
            Err(e) => return Err(busy(e)),
        }
    }
    Err(AipError::Busy("四个目标运行槽位已占用".into()))
}
#[test]
fn locks_are_scoped_and_released() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let a = shared(root).unwrap();
    let b = shared(root).unwrap();
    let first = reserve(root, "a").unwrap();
    assert!(reserve(root, "a").is_err());
    let slots: Vec<_> = ["b", "c", "d"]
        .iter()
        .map(|p| reserve(root, p).unwrap())
        .collect();
    assert!(reserve(root, "e").is_err());
    drop(first);
    assert!(reserve(root, "e").is_ok());
    drop(slots);
    assert!(crate::core::workspace::acquire_writer_lock(root).is_err());
    drop((a, b));
    let _exclusive = crate::core::workspace::acquire_writer_lock(root).unwrap();
    assert!(shared(root).is_err());
}
