//! Watcher supervision with exponential backoff restart.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use clipvault_platform::{ClipboardEvent, ClipboardWatcher, PlatformError};

/// Owns a supervised clipboard watcher thread.
pub struct WatcherSupervisor {
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl WatcherSupervisor {
    /// Spawn a supervisor that restarts `factory()` on failure with backoff.
    pub fn spawn<F>(factory: F) -> Result<(Self, Receiver<ClipboardEvent>), std::io::Error>
    where
        F: Fn() -> Box<dyn ClipboardWatcher + Send> + Send + 'static,
    {
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = Arc::clone(&stop);

        let join = thread::Builder::new()
            .name("clipvault-supervisor".into())
            .spawn(move || {
                let mut backoff = Duration::from_millis(200);
                let max_backoff = Duration::from_secs(30);

                while !stop_thread.load(Ordering::SeqCst) {
                    let mut watcher = factory();
                    match watcher.start(tx.clone()) {
                        Ok(()) => {
                            // Watcher owns its internal thread; park until stop.
                            while !stop_thread.load(Ordering::SeqCst) {
                                thread::sleep(Duration::from_millis(200));
                            }
                            let _ = watcher.stop();
                            break;
                        }
                        Err(err) => {
                            tracing::error!(
                                error = %err,
                                ?backoff,
                                "clipboard watcher failed; restarting"
                            );
                            if matches!(err, PlatformError::Unavailable(_)) {
                                // Do not spin forever on unsupported hosts.
                                thread::sleep(Duration::from_secs(5));
                            } else {
                                thread::sleep(backoff);
                                backoff = (backoff.saturating_mul(2)).min(max_backoff);
                            }
                        }
                    }
                }
            })?;

        Ok((
            Self {
                stop,
                join: Some(join),
            },
            rx,
        ))
    }

    pub fn stop(mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}
