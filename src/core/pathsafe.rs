//! 路径安全（detailed-design §8.1）：realpath 双侧 + 前缀判定 + 格式/级别校验。
//! `..` 与控制字符在 realpath 前先行拒绝。

use std::path::{Component, Path, PathBuf};

use crate::error::{Result, VpeopleError};

/// 规范化并校验目标路径位于授权根内；返回 realpath。
pub fn check_path(grant_root: &Path, target: &Path) -> Result<PathBuf> {
    if let Some(c) = target
        .components()
        .find(|c| matches!(c, Component::ParentDir))
    {
        let _ = c;
        return Err(VpeopleError::PathEscaped(target.display().to_string()));
    }
    if target
        .as_os_str()
        .to_string_lossy()
        .chars()
        .any(|c| c.is_control())
    {
        return Err(VpeopleError::PathEscaped(target.display().to_string()));
    }
    let real_target = std::fs::canonicalize(target)
        .map_err(|_| VpeopleError::PathEscaped(target.display().to_string()))?;
    let real_root = std::fs::canonicalize(grant_root)
        .map_err(|_| VpeopleError::PathEscaped(grant_root.display().to_string()))?;
    if real_target != real_root && !real_target.starts_with(&real_root) {
        return Err(VpeopleError::PathEscaped(target.display().to_string()));
    }
    Ok(real_target)
}

/// 扩展名是否在允许清单（formats 为小写扩展名数组）。
pub fn check_format(real_path: &Path, formats: &[String]) -> Result<()> {
    let ext = real_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    if formats.iter().any(|f| f == &ext) {
        Ok(())
    } else {
        Err(VpeopleError::FormatNotAllowed(ext))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_parent_dir_and_controls_before_realpath() {
        let err = check_path(Path::new("/tmp"), Path::new("/tmp/a/../etc/passwd")).unwrap_err();
        assert_eq!(err.code(), "E_PATH_ESCAPED");
        let err = check_path(Path::new("/tmp"), Path::new("/tmp/a\u{0}b")).unwrap_err();
        assert_eq!(err.code(), "E_PATH_ESCAPED");
    }

    #[test]
    fn rejects_escape_and_accepts_inside() {
        let dir = tempfile::tempdir().unwrap();
        let inside = dir.path().join("doc.md");
        std::fs::write(&inside, "x").unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(outside.path().join("o.md"), "x").unwrap();

        assert!(check_path(dir.path(), &inside).is_ok());
        let err = check_path(dir.path(), &outside.path().join("o.md")).unwrap_err();
        assert_eq!(err.code(), "E_PATH_ESCAPED");
        // 根本身合法
        assert_eq!(
            check_path(dir.path(), dir.path()).unwrap(),
            std::fs::canonicalize(dir.path()).unwrap()
        );
    }

    #[test]
    fn symlink_escape_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let secret = outside.path().join("secret.md");
        std::fs::write(&secret, "s").unwrap();
        let link = dir.path().join("link.md");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&secret, &link).unwrap();
        let err = check_path(dir.path(), &link).unwrap_err();
        assert_eq!(err.code(), "E_PATH_ESCAPED");
    }

    #[test]
    fn format_check_case_insensitive() {
        let p = Path::new("/x/Y.MD");
        assert!(check_format(p, &["md".into(), "txt".into()]).is_ok());
        let err = check_format(Path::new("/x/a.docx"), &["md".into()]).unwrap_err();
        assert_eq!(err.code(), "E_FORMAT_NOT_ALLOWED");
    }
}
