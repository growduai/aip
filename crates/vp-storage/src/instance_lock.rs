//! 实例锁：同一个数据目录只能被一个应用进程打开。
//!
//! 依据 `docs/v-people-single-machine-architecture-v1.2.md` §5.2：
//! 「每个目录可由一个独立应用进程打开。应用应使用实例锁，
//! 防止同一数据目录被多个进程以不安全方式同时操作。」
//!
//! 单机单实例的推论：同一数据目录同时开两个应用实例，
//! 两边都以为自己独占这份数据——迁移会撞、备份会互相覆盖、
//! 恢复会把对方的库换掉。锁就是在这个场景下把第二个进程挡在门外。
//!
//! 锁用标准库的文件锁实现（`File::try_lock`）：它是操作系统级的
//! 咨询锁，进程退出或崩溃时由内核自动释放，不会留下要人工清理的
//! 死锁。

use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};

use crate::error::StorageError;

/// 锁文件在实例目录里的位置。
pub fn lock_path(root: &Path) -> PathBuf {
    root.join("data").join("instance.lock")
}

/// 已持有的实例锁。
///
/// 锁的生命周期绑在这个结构上：它被丢弃时文件句柄关闭，
/// 操作系统随之释放锁。
#[derive(Debug)]
pub struct InstanceLock {
    file: File,
    path: PathBuf,
}

impl InstanceLock {
    /// 锁文件路径。
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for InstanceLock {
    fn drop(&mut self) {
        // 显式解锁：文件句柄关闭时内核也会释放，但显式释放更早，
        // 让「这个目录已经空出来」这件事在进程内是确定的。
        let _ = self.file.unlock();
    }
}

/// 拿实例锁。
///
/// 目录已经被别的进程占了就返回 `StorageError::InstanceLocked`。
///
/// 用的是操作系统级的咨询锁（`File::try_lock`）：拿不到就立刻失败，
/// 不排队等待——第二个实例等着也没意义，用户要的提示是
/// 「已经有实例在跑了」，不是「稍后会轮到您」。
pub fn acquire(root: &Path) -> Result<InstanceLock, StorageError> {
    let path = lock_path(root);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)?;

    match file.try_lock() {
        Ok(()) => Ok(InstanceLock { file, path }),
        Err(std::fs::TryLockError::WouldBlock) => Err(StorageError::InstanceLocked(path)),
        Err(std::fs::TryLockError::Error(错误)) => Err(StorageError::Io(错误)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 锁文件固定在实例的数据目录下() {
        let root = Path::new("/tmp/某个实例");
        assert_eq!(
            lock_path(root),
            root.join("data").join("instance.lock"),
            "锁文件位置是约定好的，不能随手改"
        );
    }

    #[test]
    fn 拿锁时会把数据目录建出来() {
        // 锁要早于目录结构生效：实例还没初始化时也要能先占住位置。
        let 临时 = std::env::temp_dir().join(format!("vp-lock-{}", uuid::Uuid::new_v4()));
        let root = 临时.join("实例");

        let 锁 = acquire(&root).expect("应当拿到锁");
        assert!(锁.path().exists(), "锁文件要建出来");

        drop(锁);
        std::fs::remove_dir_all(&临时).ok();
    }
}
