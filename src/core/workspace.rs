//! 工作区目录布局（detailed-design §4.2 规范目录树）与路径解析、单写者锁（D9）。

use std::path::{Path, PathBuf};

pub const DB_FILE: &str = "aip.sqlite";
pub const LOCK_FILE: &str = "workspace.lock";
/// 规范目录树（M0 先建全部目录骨架，内容按里程碑填充）。
pub const DIRS: &[&str] = &[
    "config", "people", "objects", "staging", "backups", "exports", "models",
];

/// 写锁守卫：持锁进程存活时他人写操作被拒；进程死亡 flock 自动释放（§4.5）。
/// 心跳时间戳仅用于诊断展示，不参与判定。
pub struct WorkspaceGuard {
    _file: std::fs::File,
    #[allow(dead_code)]
    pub root: PathBuf,
}

fn busy_error(path: &Path) -> crate::error::AipError {
    let mut content = String::new();
    let _ = std::fs::File::open(path).and_then(|mut f| {
        use std::io::Read;
        f.read_to_string(&mut content)
    });
    crate::error::AipError::Busy(content.trim().to_string())
}

/// 非阻塞获取写锁。已有活跃写者 → E_BUSY。
pub fn acquire_writer_lock(root: &Path) -> crate::error::Result<WorkspaceGuard> {
    use std::io::Write;
    let path = root.join(LOCK_FILE);
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(&path)?;
    #[cfg(unix)]
    {
        use std::os::unix::io::AsRawFd;
        let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
        if rc != 0 {
            return Err(busy_error(&path));
        }
    }
    #[cfg(windows)]
    {
        if let Err(e) = try_lock_exclusive(&file) {
            if e.kind() == std::io::ErrorKind::WouldBlock {
                return Err(busy_error(&path));
            }
            return Err(e.into());
        }
    }
    file.set_len(0)?;
    writeln!(
        file,
        "pid={} at={}",
        std::process::id(),
        crate::ids::now_iso()
    )?;
    file.sync_all()?;
    Ok(WorkspaceGuard {
        _file: file,
        root: root.to_path_buf(),
    })
}

/// Windows 使用 LockFileEx 独占锁，锁随句柄关闭/进程退出自动释放，语义与 flock 一致。
#[cfg(windows)]
fn try_lock_exclusive(file: &std::fs::File) -> std::io::Result<()> {
    use std::os::windows::io::AsRawHandle;
    #[repr(C)]
    #[derive(Default)]
    struct Overlapped {
        internal: usize,
        internal_high: usize,
        offset: u32,
        offset_high: u32,
        event: usize,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn LockFileEx(
            handle: *mut core::ffi::c_void,
            flags: u32,
            reserved: u32,
            low: u32,
            high: u32,
            overlapped: *mut Overlapped,
        ) -> i32;
    }
    const LOCKFILE_EXCLUSIVE_LOCK: u32 = 2;
    const LOCKFILE_FAIL_IMMEDIATELY: u32 = 1;
    const ERROR_LOCK_VIOLATION: u32 = 33;
    let mut overlapped = Overlapped::default();
    // 锁住 1 字节即可表达“唯一写者”，不依赖文件当前长度。
    let ok = unsafe {
        LockFileEx(
            file.as_raw_handle() as *mut _,
            LOCKFILE_EXCLUSIVE_LOCK | LOCKFILE_FAIL_IMMEDIATELY,
            0,
            1,
            0,
            &mut overlapped,
        )
    };
    if ok != 0 {
        return Ok(());
    }
    let code = std::io::Error::last_os_error()
        .raw_os_error()
        .unwrap_or_default() as u32;
    if code == ERROR_LOCK_VIOLATION {
        return Err(std::io::Error::new(
            std::io::ErrorKind::WouldBlock,
            "workspace is locked by another writer",
        ));
    }
    Err(std::io::Error::last_os_error())
}

pub fn db_path(root: &Path) -> PathBuf {
    root.join(DB_FILE)
}

/// 解析顺序（configuration.md §9）：CLI 参数 > `AIP_WORKSPACE` > 当前目录。
pub fn resolve(explicit: Option<&Path>) -> PathBuf {
    if let Some(p) = explicit {
        return p.to_path_buf();
    }
    if let Ok(p) = std::env::var("AIP_WORKSPACE") {
        if !p.is_empty() {
            return PathBuf::from(p);
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

pub fn ensure_dirs(root: &Path) -> std::io::Result<()> {
    for d in DIRS {
        std::fs::create_dir_all(root.join(d))?;
    }
    Ok(())
}

pub fn missing_dirs(root: &Path) -> Vec<String> {
    DIRS.iter()
        .filter(|d| !root.join(d).is_dir())
        .map(|d| (*d).to_string())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_prefers_explicit_over_env() {
        // 不污染真实环境变量：直接测显式参数分支
        let p = resolve(Some(Path::new("/tmp/x")));
        assert_eq!(p, PathBuf::from("/tmp/x"));
    }

    #[cfg(windows)]
    #[test]
    fn windows_writer_lock_is_exclusive_and_released() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root).unwrap();
        let guard = acquire_writer_lock(root).unwrap();
        let err = match acquire_writer_lock(root) {
            Err(e) => e,
            Ok(g) => {
                drop(g);
                panic!("second lock should fail")
            }
        };
        assert_eq!(err.code(), "E_BUSY");
        drop(guard);
        assert!(acquire_writer_lock(root).is_ok());
    }
}
