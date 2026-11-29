//! Shared daemon state and request handling.

use std::sync::{Arc, Mutex};

use clipvault_core::formats::{infer_kind, load_format_bytes, offload_large_formats};
use clipvault_core::ipc::{
    Command, ItemSummary, Request, Response, ResponseResult, PROTOCOL_VERSION,
};
use clipvault_core::model::{FormatPayload, NewClipboardItem};
use clipvault_core::{
    BlobStore, CaptureOutcome, Config, PrivacyFilters, SelfCopyGuard, Store, DEFAULT_BLOB_THRESHOLD,
};
use clipvault_platform::ClipboardEvent;

/// Mutable runtime flags shared between watcher and IPC.
#[derive(Debug)]
pub struct RuntimeState {
    pub paused: bool,
    pub self_copy: SelfCopyGuard,
    pub privacy: PrivacyFilters,
}

impl Default for RuntimeState {
    fn default() -> Self {
        Self {
            paused: false,
            self_copy: SelfCopyGuard::default(),
            privacy: PrivacyFilters::from_config(&clipvault_core::PrivacyConfig::default())
                .expect("default privacy filters"),
        }
    }
}

/// Process a single IPC request against the store / runtime flags.
pub fn handle_request(
    store: &Store,
    _config: &Config,
    blobs: &BlobStore,
    runtime: &Mutex<RuntimeState>,
    req: Request,
) -> Response {
    if req.v != PROTOCOL_VERSION {
        return Response::err(
            req.id,
            format!(
                "unsupported protocol version {}; server speaks {PROTOCOL_VERSION}",
                req.v
            ),
        );
    }

    let result = match req.cmd {
        Command::Ping => Ok(ResponseResult::Pong {
            version: clipvault_core::version().to_string(),
        }),
        Command::List { limit, offset } => {
            store
                .list(limit, offset)
                .map(|items| ResponseResult::Items {
                    items: items.iter().map(ItemSummary::from_item).collect(),
                })
        }
        Command::Search { query, limit } => {
            store
                .search(&query, limit)
                .map(|items| ResponseResult::Items {
                    items: items.iter().map(ItemSummary::from_item).collect(),
                })
        }
        Command::Delete { id } => store.delete(id).map(|()| ResponseResult::Deleted { id }),
        Command::Clear => store.clear().map(|deleted| ResponseResult::Cleared {
            deleted: deleted as u64,
        }),
        Command::Pause => {
            if let Ok(mut rt) = runtime.lock() {
                rt.paused = true;
            }
            Ok(ResponseResult::Empty)
        }
        Command::Resume => {
            if let Ok(mut rt) = runtime.lock() {
                rt.paused = false;
            }
            Ok(ResponseResult::Empty)
        }
        Command::Status => {
            let paused = runtime.lock().map(|rt| rt.paused).unwrap_or(false);
            match (store.count(), store.total_size()) {
                (Ok(item_count), Ok(total_bytes)) => Ok(ResponseResult::Status {
                    paused,
                    item_count,
                    total_bytes,
                }),
                (Err(err), _) | (_, Err(err)) => Err(err),
            }
        }
        Command::Paste { id } => {
            paste_item(store, blobs, runtime, id).map(|()| ResponseResult::Pasted { id })
        }
        Command::Pin { id, pinned } => store
            .set_pinned(id, pinned)
            .map(|()| ResponseResult::Pinned { id, pinned }),
    };

    match result {
        Ok(result) => Response::ok(req.id, result),
        Err(err) => Response::err(req.id, err.to_string()),
    }
}

fn paste_item(
    store: &Store,
    blobs: &BlobStore,
    runtime: &Mutex<RuntimeState>,
    id: i64,
) -> Result<(), clipvault_core::CoreError> {
    let item = store.get(id)?;
    let mut formats = Vec::new();
    for format in &item.formats {
        let bytes = load_format_bytes(format, blobs)?;
        formats.push(FormatPayload {
            mime: format.mime.clone(),
            size: bytes.len() as u64,
            inline_data: Some(bytes),
            blob_path: None,
        });
    }

    if let Ok(rt) = runtime.lock() {
        rt.self_copy.remember(&formats);
    }

    write_clipboard(&formats).map_err(|err| {
        clipvault_core::CoreError::Storage(format!("clipboard write failed: {err}"))
    })?;
    store.touch(id, chrono::Utc::now())?;
    Ok(())
}

fn write_clipboard(formats: &[FormatPayload]) -> Result<(), String> {
    #[cfg(windows)]
    {
        clipvault_platform_windows::set_clipboard(formats).map_err(|err| err.to_string())
    }
    #[cfg(not(windows))]
    {
        let _ = formats;
        Err("paste-back is only implemented on Windows in this milestone".into())
    }
}

/// Persist a clipboard event unless capture is paused or it is our own write-back.
pub fn ingest_event(
    store: &Store,
    config: &Config,
    blobs: &BlobStore,
    runtime: &Arc<Mutex<RuntimeState>>,
    event: ClipboardEvent,
) {
    let paused = runtime
        .lock()
        .map(|rt| rt.paused || config.watcher.paused)
        .unwrap_or(true);
    if paused {
        tracing::debug!("capture paused; ignoring clipboard event");
        return;
    }

    if let Ok(rt) = runtime.lock() {
        if let Some(reason) = rt.privacy.check_app(event.source_app.as_deref()) {
            tracing::info!(
                reason = reason.as_str(),
                app = event.source_app.as_deref().unwrap_or(""),
                "privacy filter dropped capture"
            );
            return;
        }
        if let Some(reason) = rt.privacy.check_text(&event.searchable_text) {
            tracing::info!(reason = reason.as_str(), "privacy filter dropped capture");
            return;
        }
    }

    if runtime
        .lock()
        .map(|rt| rt.self_copy.should_ignore(&event.formats))
        .unwrap_or(false)
    {
        tracing::debug!("ignoring self-copy clipboard event");
        return;
    }

    let mut formats = event.formats;
    if let Err(err) = offload_large_formats(&mut formats, blobs, DEFAULT_BLOB_THRESHOLD) {
        tracing::warn!(error = %err, "blob offload failed");
        return;
    }

    let kind = infer_kind(&formats);
    let new_item = NewClipboardItem {
        content_hash: String::new(),
        kind,
        pinned: false,
        source_app: event.source_app,
        searchable_text: event.searchable_text,
        formats,
    };

    match store.capture(new_item, config) {
        Ok(CaptureOutcome::Inserted { id }) => {
            tracing::info!(id, kind = kind.as_str(), "captured clipboard item");
            if let Err(err) = store.apply_retention(config) {
                tracing::warn!(error = %err, "retention pass failed");
            }
        }
        Ok(CaptureOutcome::Deduped { id }) => {
            tracing::debug!(id, "deduped clipboard item");
        }
        Ok(CaptureOutcome::SkippedOversized {
            size,
            limit,
            hash_prefix,
        }) => {
            tracing::warn!(size, limit, hash_prefix = %hash_prefix, "skipped oversized item");
        }
        Err(err) => tracing::error!(error = %err, "failed to capture clipboard item"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clipvault_core::ipc::{Command, ResponseBody, ResponseResult};
    use clipvault_core::model::FormatPayload;
    use clipvault_core::PrivacyConfig;
    use tempfile::tempdir;

    fn test_blobs() -> BlobStore {
        let dir = tempdir().expect("temp");
        // Leak the tempdir for the test process lifetime of the store path.
        let path = dir.keep();
        BlobStore::new(path).expect("blobs")
    }

    #[test]
    fn pause_and_status_roundtrip() {
        let store = Store::open_in_memory().expect("store");
        let config = Config::default();
        let blobs = test_blobs();
        let runtime = Mutex::new(RuntimeState::default());

        let pause = handle_request(
            &store,
            &config,
            &blobs,
            &runtime,
            Request::new(1, Command::Pause),
        );
        assert!(matches!(
            pause.body,
            ResponseBody::Ok {
                result: ResponseResult::Empty
            }
        ));
    }

    #[test]
    fn ingest_respects_pause() {
        let store = Store::open_in_memory().expect("store");
        let config = Config::default();
        let blobs = test_blobs();
        let runtime = Arc::new(Mutex::new(RuntimeState {
            paused: true,
            ..RuntimeState::default()
        }));
        let event = ClipboardEvent {
            formats: vec![FormatPayload::text_plain("secret")],
            searchable_text: "secret".into(),
            source_app: None,
        };
        ingest_event(&store, &config, &blobs, &runtime, event);
        assert_eq!(store.count().expect("count"), 0);
    }

    #[test]
    fn ingest_respects_blocked_app() {
        let store = Store::open_in_memory().expect("store");
        let config = Config::default();
        let blobs = test_blobs();
        let privacy = PrivacyFilters::from_config(&PrivacyConfig {
            blocked_apps: vec!["keepass".into()],
            ..PrivacyConfig::default()
        })
        .expect("privacy");
        let runtime = Arc::new(Mutex::new(RuntimeState {
            privacy,
            ..RuntimeState::default()
        }));
        let event = ClipboardEvent {
            formats: vec![FormatPayload::text_plain("secret")],
            searchable_text: "secret".into(),
            source_app: Some(r"C:\Apps\KeePass\KeePass.exe".into()),
        };
        ingest_event(&store, &config, &blobs, &runtime, event);
        assert_eq!(store.count().expect("count"), 0);
    }

    #[test]
    fn ingest_respects_ignore_regex() {
        let store = Store::open_in_memory().expect("store");
        let config = Config::default();
        let blobs = test_blobs();
        let privacy = PrivacyFilters::from_config(&PrivacyConfig {
            ignore_regexes: vec![r"(?i)password\s*[:=]".into()],
            ..PrivacyConfig::default()
        })
        .expect("privacy");
        let runtime = Arc::new(Mutex::new(RuntimeState {
            privacy,
            ..RuntimeState::default()
        }));
        let event = ClipboardEvent {
            formats: vec![FormatPayload::text_plain("Password: hunter2")],
            searchable_text: "Password: hunter2".into(),
            source_app: None,
        };
        ingest_event(&store, &config, &blobs, &runtime, event);
        assert_eq!(store.count().expect("count"), 0);
    }

    #[test]
    fn ingest_ignores_self_copy() {
        let store = Store::open_in_memory().expect("store");
        let config = Config::default();
        let blobs = test_blobs();
        let runtime = Arc::new(Mutex::new(RuntimeState::default()));
        let formats = vec![FormatPayload::text_plain("from-history")];
        runtime.lock().unwrap().self_copy.remember(&formats);
        let event = ClipboardEvent {
            formats,
            searchable_text: "from-history".into(),
            source_app: None,
        };
        ingest_event(&store, &config, &blobs, &runtime, event);
        assert_eq!(store.count().expect("count"), 0);
    }

    #[test]
    fn list_after_ingest() {
        let store = Store::open_in_memory().expect("store");
        let config = Config::default();
        let blobs = test_blobs();
        let runtime = Arc::new(Mutex::new(RuntimeState::default()));
        let event = ClipboardEvent {
            formats: vec![FormatPayload::text_plain("hello ipc")],
            searchable_text: "hello ipc".into(),
            source_app: None,
        };
        ingest_event(&store, &config, &blobs, &runtime, event);
        let resp = handle_request(
            &store,
            &config,
            &blobs,
            &runtime,
            Request::new(
                1,
                Command::List {
                    limit: 10,
                    offset: 0,
                },
            ),
        );
        match resp.body {
            ResponseBody::Ok {
                result: ResponseResult::Items { items },
            } => {
                assert_eq!(items.len(), 1);
                assert!(items[0].searchable_text.contains("hello"));
            }
            other => panic!("unexpected {other:?}"),
        }
    }
}
