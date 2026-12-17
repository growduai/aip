//! 工作区目录布局（detailed-design §4.2 规范目录树）与路径解析、单写者锁（D9）。

use std::path::{Path, PathBuf};

pub const DB_FILE: &str = "vpeople.sqlite";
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

fn busy_error(path: &Path) -> crate::error::VpeopleError {
    let mut content = String::new();
    let _ = std::fs::File::open(path).and_then(|mut f| {
        use std::io::Read;
        f.read_to_string(&mut content)
    });
    crate::error::VpeopleError::Busy(content.trim().to_string())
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
    #[cfg(not(unix))]
    {
        return Err(crate::error::VpeopleError::Busy(
            "windows 写锁随跨平台里程碑接入".into(),
        ));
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

pub fn db_path(root: &Path) -> PathBuf {
    root.join(DB_FILE)
}

/// 解析顺序（configuration.md §9）：CLI 参数 > `VPEOPLE_WORKSPACE` > 当前目录。
pub fn resolve(explicit: Option<&Path>) -> PathBuf {
    if let Some(p) = explicit {
        return p.to_path_buf();
    }
    if let Ok(p) = std::env::var("VPEOPLE_WORKSPACE") {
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
}
