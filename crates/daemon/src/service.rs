//! Daemon supervision: config, store, watcher, IPC.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result};
use clipvault_core::{AppPaths, BlobStore, Config, Store};
use clipvault_platform::ClipboardWatcher;

use crate::app::{self, RuntimeState};
use crate::instance::InstanceLock;
use crate::ipc;
use crate::shutdown;
use crate::supervisor::WatcherSupervisor;

pub fn run_daemon() -> Result<()> {
    let _lock = InstanceLock::acquire().context("single-instance lock")?;
    crate::logging::init().ok();

    let shutdown_flag = Arc::new(AtomicBool::new(false));
    shutdown::install(Arc::clone(&shutdown_flag))?;

    let config = load_config()?;
    let paths = AppPaths::resolve(&config)?;
    paths.ensure_directories()?;

    let store = Store::open(&paths.database_file)
        .with_context(|| format!("open db {}", paths.database_file.display()))?;
    let blobs = BlobStore::new(&paths.blobs_dir)
        .with_context(|| format!("open blobs {}", paths.blobs_dir.display()))?;
    let report = store.apply_retention(&config)?;
    if report.deleted > 0 {
        tracing::info!(deleted = report.deleted, "startup retention complete");
    }

    let privacy = clipvault_core::PrivacyFilters::from_config(&config.privacy)
        .context("compile privacy filters")?;
    let runtime = Arc::new(Mutex::new(RuntimeState {
        paused: config.watcher.paused,
        privacy,
        ..RuntimeState::default()
    }));

    let capture_primary = config.watcher.capture_primary;
    let (supervisor, rx) = WatcherSupervisor::spawn(move || create_watcher(capture_primary))
        .context("spawn watcher supervisor")?;
    tracing::info!("clipboard watcher supervisor started");

    let store_for_events = Store::open(&paths.database_file)?;
    let blobs_for_events = BlobStore::new(&paths.blobs_dir)?;
    let config_for_events = config.clone();
    let runtime_for_events = Arc::clone(&runtime);
    let ingest_stop = Arc::clone(&shutdown_flag);
    thread::Builder::new()
        .name("clipvault-ingest".into())
        .spawn(move || {
            while !ingest_stop.load(Ordering::SeqCst) {
                match rx.recv_timeout(Duration::from_millis(200)) {
                    Ok(event) => {
                        app::ingest_event(
                            &store_for_events,
                            &config_for_events,
                            &blobs_for_events,
                            &runtime_for_events,
                            event,
                        );
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
        })
        .context("spawn ingest thread")?;

    let store_for_ipc = Store::open(&paths.database_file)?;
    let blobs_for_ipc = blobs.clone();
    let config_for_ipc = config.clone();
    let runtime_for_ipc = Arc::clone(&runtime);
    let ipc_stop = Arc::clone(&shutdown_flag);

    let ipc_thread = thread::Builder::new()
        .name("clipvault-ipc".into())
        .spawn(move || {
            let result = ipc::serve_until(ipc_stop, move |req| {
                app::handle_request(
                    &store_for_ipc,
                    &config_for_ipc,
                    &blobs_for_ipc,
                    &runtime_for_ipc,
                    req,
                )
            });
            if let Err(err) = result {
                tracing::error!(error = %err, "IPC server exited");
            }
        })
        .context("spawn IPC thread")?;

    while !shutdown_flag.load(Ordering::SeqCst) {
        thread::sleep(Duration::from_millis(200));
    }

    tracing::info!("shutting down daemon");
    supervisor.stop();
    // Dropping IPC thread: serve_until observes the flag.
    let _ = ipc_thread.join();
    drop(store);
    tracing::info!("daemon stopped cleanly");
    Ok(())
}

fn load_config() -> Result<Config> {
    let defaults = Config::default();
    let paths = AppPaths::resolve(&defaults)?;
    paths.ensure_directories()?;
    let config = Config::load_or_default(&paths.config_file)?;
    if !paths.config_file.exists() {
        config.save(&paths.config_file)?;
        tracing::info!(path = %paths.config_file.display(), "wrote default config");
    }
    Ok(config)
}

fn create_watcher(capture_primary: bool) -> Box<dyn ClipboardWatcher + Send> {
    #[cfg(windows)]
    {
        let _ = capture_primary;
        Box::new(clipvault_platform_windows::WindowsClipboardWatcher::default())
    }
    #[cfg(target_os = "linux")]
    {
        Box::new(clipvault_platform_linux::LinuxClipboardWatcher::new(
            capture_primary,
        ))
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = capture_primary;
        struct Unsupported;
        impl ClipboardWatcher for Unsupported {
            fn start(
                &mut self,
                _tx: std::sync::mpsc::Sender<clipvault_platform::ClipboardEvent>,
            ) -> Result<(), clipvault_platform::PlatformError> {
                Err(clipvault_platform::PlatformError::Unavailable(
                    "unsupported platform".into(),
                ))
            }
            fn stop(&mut self) -> Result<(), clipvault_platform::PlatformError> {
                Ok(())
            }
        }
        Box::new(Unsupported)
    }
}
