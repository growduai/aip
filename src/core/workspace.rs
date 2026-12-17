//! 工作区目录布局（detailed-design §4.2 规范目录树）与路径解析。

use std::path::{Path, PathBuf};

pub const DB_FILE: &str = "vpeople.sqlite";
pub const LOCK_FILE: &str = "workspace.lock";
/// 规范目录树（M0 先建全部目录骨架，内容按里程碑填充）。
pub const DIRS: &[&str] = &[
    "config", "people", "objects", "staging", "backups", "exports", "models",
];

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
    DIRS
        .iter()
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
