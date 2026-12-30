//! Common process limits. Strict jobs fail closed if the OS sandbox is unavailable.
#[derive(Debug, thiserror::Error)]
pub enum RunError {
    #[error("{0}")]
    Busy(String),
    #[error("{0}")]
    Usage(String),
    #[error("{0}")]
    PolicyDenied(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}
type Result<T> = std::result::Result<T, RunError>;
use std::{path::Path, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Command,
};

pub fn command(entry: &Path, package: &Path, work: &Path, strict: bool) -> Result<Command> {
    let mut cmd = if strict {
        restricted(entry, package, work)?
    } else {
        Command::new(entry)
    };
    cmd.current_dir(work).env_clear();
    for key in [
        "PATH",
        "LANG",
        "LC_ALL",
        "SYSTEMROOT",
        "SystemRoot",
        "COMSPEC",
        "PATHEXT",
        "WINDIR",
        "AIV_FONT",
        "HOME",
        "TMPDIR",
        "TEMP",
        "TMP",
    ] {
        if let Some(v) = std::env::var_os(key) {
            cmd.env(key, v);
        }
    }
    if strict {
        cmd.env("HOME", work)
            .env("TMPDIR", work)
            .env("PATH", "/usr/bin:/bin:/usr/local/bin:/opt/homebrew/bin");
    }
    Ok(cmd)
}

#[cfg(target_os = "macos")]
fn restricted(entry: &Path, package: &Path, work: &Path) -> Result<Command> {
    let mut cmd = Command::new("/usr/bin/sandbox-exec");
    cmd.arg("-D").arg(format!("PKG={}",package.canonicalize()?.display()))
    .arg("-D").arg(format!("WORK={}",work.canonicalize()?.display()))
    .arg("-p").arg(r#"(version 1)
    (deny default)
    (import "system.sb")
    (allow process-exec process-fork sysctl-read)
    (allow file-read-metadata file-map-executable process-info*)
    (allow file-read* (subpath "/usr") (subpath "/bin") (subpath "/System") (subpath "/Library/Frameworks") (subpath "/opt/homebrew") (subpath "/private/etc") (subpath "/dev") (subpath (param "PKG")))
    (allow file-read* file-write* (subpath (param "WORK")) (literal "/dev/null"))
    (deny network*)"#).arg(entry);
    Ok(cmd)
}

#[cfg(target_os = "linux")]
fn restricted(entry: &Path, package: &Path, work: &Path) -> Result<Command> {
    let mut cmd = Command::new("/usr/bin/bwrap");
    cmd.args([
        "--unshare-all",
        "--die-with-parent",
        "--proc",
        "/proc",
        "--dev",
        "/dev",
        "--tmpfs",
        "/tmp",
    ]);
    for p in ["/usr", "/bin", "/lib", "/lib64", "/etc/ld.so.cache"] {
        if Path::new(p).exists() {
            cmd.args(["--ro-bind", p, p]);
        }
    }
    cmd.arg("--ro-bind")
        .arg(package)
        .arg(package)
        .arg("--bind")
        .arg(work)
        .arg(work)
        .arg("--chdir")
        .arg(work)
        .arg("--")
        .arg(entry);
    Ok(cmd)
}
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn restricted(_: &Path, _: &Path, _: &Path) -> Result<Command> {
    Err(RunError::PolicyDenied("本平台尚未配置严格隔离".into()))
}

#[cfg(unix)]
struct Group(i32);
#[cfg(unix)]
impl Drop for Group {
    fn drop(&mut self) {
        // This process group is created exclusively for the child.
        unsafe {
            libc::kill(-self.0, libc::SIGKILL);
        }
    }
}

pub async fn run(mut cmd: Command, input: Vec<u8>, seconds: u64) -> Result<Vec<u8>> {
    use std::process::Stdio;
    let seconds = seconds.clamp(1, 120);
    #[cfg(unix)]
    {
        cmd.process_group(0);
        unsafe {
            cmd.pre_exec(move || {
                for (resource, value) in [
                    #[cfg(target_os = "linux")]
                    (libc::RLIMIT_AS, 4_u64 * 1024 * 1024 * 1024),
                    (libc::RLIMIT_CPU, seconds),
                    (libc::RLIMIT_FSIZE, 512 * 1024 * 1024),
                ] {
                    let limit = libc::rlimit {
                        rlim_cur: value as _,
                        rlim_max: value as _,
                    };
                    if libc::setrlimit(resource, &limit) != 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                }
                Ok(())
            });
        }
    }
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(if cfg!(test) {
            Stdio::inherit()
        } else {
            Stdio::null()
        })
        .kill_on_drop(true)
        .spawn()?;
    #[cfg(unix)]
    let _group = child.id().map(|id| Group(id as i32));
    tokio::time::timeout(Duration::from_secs(seconds), async {
        let mut stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let writer = async move {
            stdin.write_all(&input).await?;
            stdin.shutdown().await
        };
        let reader = async {
            let mut buf = Vec::new();
            stdout.take(4_194_305).read_to_end(&mut buf).await?;
            if buf.len() > 4_194_304 {
                return Err(std::io::Error::other("进程输出超过 4 MiB"));
            }
            Ok(buf)
        };
        let (_, buf) = tokio::try_join!(writer, reader)?;
        let status = child.wait().await?;
        if !status.success() {
            return Err(RunError::Usage(format!(
                "PROCESS_FAILED：退出状态 {status}"
            )));
        }
        Ok(buf)
    })
    .await
    .map_err(|_| RunError::Busy("能力调用超时".into()))?
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    #[tokio::test]
    async fn runtime_caps() {
        let mut cmd = Command::new("/bin/sh");
        cmd.args(["-c", "sleep 8"]);
        assert!(matches!(run(cmd, vec![], 1).await, Err(RunError::Busy(_))));
        let mut cmd = Command::new("/bin/sh");
        cmd.args(["-c", "head -c 5000000 /dev/zero"]);
        assert!(run(cmd, vec![], 5)
            .await
            .unwrap_err()
            .to_string()
            .contains("4 MiB"));
    }
    #[tokio::test]
    #[ignore = "requires host OS sandbox"]
    async fn strict_workspace() {
        let dir = tempfile::tempdir().unwrap();
        let work = dir.path().join("work");
        std::fs::create_dir(&work).unwrap();
        std::fs::write(dir.path().join("outside"), "unrelated").unwrap();
        let mut cmd = command(Path::new("/bin/sh"), &work, &work, true).unwrap();
        cmd.args(["-c", "echo ok > inside && ! cat ../outside && cat inside"]);
        assert_eq!(run(cmd, vec![], 5).await.unwrap(), b"ok\n");
    }
}
