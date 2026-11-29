//! Cross-platform graceful shutdown signals.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Install Ctrl+C / SIGTERM handlers that flip `flag`.
pub fn install(flag: Arc<AtomicBool>) -> anyhow::Result<()> {
    let flag_ctrlc = Arc::clone(&flag);
    ctrlc::set_handler(move || {
        tracing::info!("shutdown signal received");
        flag_ctrlc.store(true, Ordering::SeqCst);
    })?;

    #[cfg(windows)]
    {
        // Best-effort: also observe console control for logoff/shutdown.
        windows_console::install(flag)?;
    }

    Ok(())
}

#[cfg(windows)]
mod windows_console {
    use super::*;
    use std::sync::OnceLock;

    use windows_sys::Win32::System::Console::{
        SetConsoleCtrlHandler, CTRL_CLOSE_EVENT, CTRL_LOGOFF_EVENT, CTRL_SHUTDOWN_EVENT,
    };

    static FLAG: OnceLock<Arc<AtomicBool>> = OnceLock::new();

    pub fn install(flag: Arc<AtomicBool>) -> anyhow::Result<()> {
        let _ = FLAG.set(flag);
        let ok = unsafe { SetConsoleCtrlHandler(Some(handler), 1) };
        if ok == 0 {
            anyhow::bail!(
                "SetConsoleCtrlHandler failed: {}",
                std::io::Error::last_os_error()
            );
        }
        Ok(())
    }

    unsafe extern "system" fn handler(ctrl_type: u32) -> i32 {
        match ctrl_type {
            CTRL_CLOSE_EVENT | CTRL_LOGOFF_EVENT | CTRL_SHUTDOWN_EVENT => {
                if let Some(flag) = FLAG.get() {
                    tracing::info!(ctrl_type, "console control shutdown");
                    flag.store(true, Ordering::SeqCst);
                }
                1
            }
            _ => 0,
        }
    }
}
