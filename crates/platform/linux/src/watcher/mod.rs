//! Linux clipboard watcher.
//!
//! On Linux this uses X11 XFixes selection notifications (event-driven, not
//! polling). Wayland/`wlr-data-control` lands in a later milestone.

use std::sync::mpsc::Sender;

use clipvault_platform::{ClipboardEvent, ClipboardWatcher, PlatformError};

#[cfg(target_os = "linux")]
mod x11;

/// Linux clipboard watcher (X11/XFixes on Linux hosts).
#[derive(Debug, Default)]
pub struct LinuxClipboardWatcher {
    /// Also watch PRIMARY selection (X11 middle-click paste).
    pub capture_primary: bool,
    #[cfg(target_os = "linux")]
    inner: Option<Inner>,
    #[cfg(not(target_os = "linux"))]
    running: bool,
}

#[cfg(target_os = "linux")]
struct Inner {
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    join: Option<std::thread::JoinHandle<()>>,
}

impl LinuxClipboardWatcher {
    pub fn new(capture_primary: bool) -> Self {
        Self {
            capture_primary,
            #[cfg(target_os = "linux")]
            inner: None,
            #[cfg(not(target_os = "linux"))]
            running: false,
        }
    }

    pub fn is_running(&self) -> bool {
        #[cfg(target_os = "linux")]
        {
            self.inner.is_some()
        }
        #[cfg(not(target_os = "linux"))]
        {
            self.running
        }
    }
}

impl ClipboardWatcher for LinuxClipboardWatcher {
    fn start(&mut self, tx: Sender<ClipboardEvent>) -> Result<(), PlatformError> {
        #[cfg(target_os = "linux")]
        {
            use std::sync::atomic::AtomicBool;
            use std::sync::Arc;
            use std::thread;
            use std::time::Duration;

            if self.inner.is_some() {
                return Ok(());
            }
            let stop = Arc::new(AtomicBool::new(false));
            let stop_thread = Arc::clone(&stop);
            let capture_primary = self.capture_primary;
            let join = thread::Builder::new()
                .name("clipvault-x11".into())
                .spawn(move || {
                    if let Err(err) = x11::run(tx, stop_thread, capture_primary) {
                        tracing::error!(error = %err, "X11 clipboard watcher exited");
                    }
                })
                .map_err(|err| PlatformError::Operation(err.to_string()))?;
            // Give the connection a moment to fail fast if DISPLAY is missing.
            thread::sleep(Duration::from_millis(50));
            self.inner = Some(Inner {
                stop,
                join: Some(join),
            });
            Ok(())
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = tx;
            Err(PlatformError::Unavailable(
                "Linux clipboard watcher requires a Linux host".into(),
            ))
        }
    }

    fn stop(&mut self) -> Result<(), PlatformError> {
        #[cfg(target_os = "linux")]
        {
            use std::sync::atomic::Ordering;
            if let Some(mut inner) = self.inner.take() {
                inner.stop.store(true, Ordering::SeqCst);
                if let Some(join) = inner.join.take() {
                    let _ = join.join();
                }
            }
            Ok(())
        }
        #[cfg(not(target_os = "linux"))]
        {
            self.running = false;
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn watcher_start_respects_target_os() {
        let mut watcher = LinuxClipboardWatcher::new(false);
        let (tx, _rx) = mpsc::channel();
        let result = watcher.start(tx);
        if cfg!(target_os = "linux") {
            // May succeed with DISPLAY, or fail if headless — both are acceptable.
            if result.is_ok() {
                assert!(watcher.is_running());
                assert!(watcher.stop().is_ok());
            }
        } else {
            assert!(result.is_err());
            assert!(!watcher.is_running());
        }
    }
}
