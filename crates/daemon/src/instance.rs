//! Single-instance lock for the daemon process.

use std::fs::File;
use std::path::PathBuf;

use anyhow::{anyhow, bail, Result};
use clipvault_core::{AppPaths, Config};

/// Holds an OS-level exclusive lock for the lifetime of the daemon.
pub struct InstanceLock {
    _file: File,
    #[allow(dead_code)]
    path: PathBuf,
}

impl InstanceLock {
    /// Acquire the lock or return an error if another daemon is running.
    pub fn acquire() -> Result<Self> {
        let paths =
            AppPaths::resolve(&Config::default()).map_err(|err| anyhow!(err.to_string()))?;
        paths
            .ensure_directories()
            .map_err(|err| anyhow!(err.to_string()))?;
        let path = paths.state_dir.join("daemon.lock");

        #[cfg(windows)]
        let file = {
            use std::os::windows::fs::OpenOptionsExt;
            // share_mode(0) == exclusive; second process gets sharing violation.
            match std::fs::OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(false)
                .share_mode(0)
                .open(&path)
            {
                Ok(f) => f,
                Err(err) if err.raw_os_error() == Some(32) => {
                    bail!("another clipvault-daemon instance is already running");
                }
                Err(err) => {
                    return Err(anyhow!("open lock {}: {err}", path.display()));
                }
            }
        };

        #[cfg(unix)]
        let file = {
            use anyhow::Context;
            use std::io::Write;
            let mut file = std::fs::OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(false)
                .open(&path)
                .with_context(|| format!("open lock {}", path.display()))?;
            flock_exclusive(&file)?;
            file.set_len(0)?;
            writeln!(file, "{}", std::process::id())?;
            file
        };

        #[cfg(not(any(windows, unix)))]
        {
            let _ = path;
            bail!("single-instance lock unsupported on this platform");
        }

        #[cfg(any(windows, unix))]
        Ok(Self { _file: file, path })
    }
}

#[cfg(unix)]
fn flock_exclusive(file: &File) -> Result<()> {
    use std::os::unix::io::AsRawFd;
    let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if rc != 0 {
        bail!("another clipvault-daemon instance holds the lock");
    }
    Ok(())
}
