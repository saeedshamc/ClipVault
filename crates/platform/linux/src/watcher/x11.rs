//! X11 XFixes clipboard watcher.
//!
//! Typechecked on all hosts; only invoked from the Linux watcher start path.

#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::Duration;

use clipvault_core::model::FormatPayload;
use clipvault_platform::ClipboardEvent;
use x11rb::connection::Connection;
use x11rb::protocol::xfixes::{self, ConnectionExt as _};
use x11rb::protocol::xproto::{
    AtomEnum, ConnectionExt as _, CreateWindowAux, EventMask, Property, SelectionNotifyEvent,
    WindowClass,
};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;
use x11rb::COPY_DEPTH_FROM_PARENT;

const INCR_CHUNK_WAIT: Duration = Duration::from_millis(50);

pub fn run(
    tx: Sender<ClipboardEvent>,
    stop: Arc<AtomicBool>,
    capture_primary: bool,
) -> Result<(), String> {
    let (conn, screen_num) = RustConnection::connect(None)
        .map_err(|err| format!("X11 connect failed (is DISPLAY set?): {err}"))?;
    let screen = &conn.setup().roots[screen_num];

    let xfixes = conn
        .query_extension(b"XFIXES")
        .map_err(|err| err.to_string())?
        .reply()
        .map_err(|err| err.to_string())?;
    if !xfixes.present {
        return Err("XFixes extension is not available on this X server".into());
    }
    let _ = conn
        .xfixes_query_version(5, 0)
        .map_err(|err| err.to_string())?
        .reply()
        .map_err(|err| err.to_string())?;

    let win = conn.generate_id().map_err(|err| err.to_string())?;
    conn.create_window(
        COPY_DEPTH_FROM_PARENT,
        win,
        screen.root,
        0,
        0,
        1,
        1,
        0,
        WindowClass::INPUT_OUTPUT,
        0,
        &CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE),
    )
    .map_err(|err| err.to_string())?
    .check()
    .map_err(|err| err.to_string())?;

    let clipboard = intern(&conn, b"CLIPBOARD")?;
    let primary = u32::from(AtomEnum::PRIMARY);
    let utf8 = intern(&conn, b"UTF8_STRING")?;
    let incr = intern(&conn, b"INCR")?;
    let property = intern(&conn, b"CLIPVAULT_CLIPBOARD")?;

    let mask = xfixes::SelectionEventMask::SET_SELECTION_OWNER
        | xfixes::SelectionEventMask::SELECTION_WINDOW_DESTROY
        | xfixes::SelectionEventMask::SELECTION_CLIENT_CLOSE;

    conn.xfixes_select_selection_input(win, clipboard, mask)
        .map_err(|err| err.to_string())?
        .check()
        .map_err(|err| err.to_string())?;
    if capture_primary {
        conn.xfixes_select_selection_input(win, primary, mask)
            .map_err(|err| err.to_string())?
            .check()
            .map_err(|err| err.to_string())?;
    }

    tracing::info!(capture_primary, "X11 XFixes clipboard watcher ready");

    while !stop.load(Ordering::SeqCst) {
        conn.flush().map_err(|err| err.to_string())?;
        let event = match conn.poll_for_event() {
            Ok(Some(ev)) => ev,
            Ok(None) => {
                std::thread::sleep(Duration::from_millis(25));
                continue;
            }
            Err(err) => return Err(err.to_string()),
        };

        if let Event::XfixesSelectionNotify(ev) = event {
            // Read immediately — X11 content vanishes when the owner exits.
            match read_selection(&conn, win, ev.selection, utf8, incr, property) {
                Ok(Some(text)) if !text.is_empty() => {
                    let event = ClipboardEvent {
                        formats: vec![FormatPayload::text_plain(&text)],
                        searchable_text: text,
                        source_app: None,
                    };
                    let _ = tx.send(event);
                }
                Ok(_) => {}
                Err(err) => {
                    tracing::warn!(error = %err, "failed to read X11 selection");
                }
            }
        }
    }

    let _ = conn.destroy_window(win);
    Ok(())
}

fn intern(conn: &RustConnection, name: &[u8]) -> Result<u32, String> {
    Ok(conn
        .intern_atom(false, name)
        .map_err(|err| err.to_string())?
        .reply()
        .map_err(|err| err.to_string())?
        .atom)
}

fn read_selection(
    conn: &RustConnection,
    win: u32,
    selection: u32,
    utf8: u32,
    incr: u32,
    property: u32,
) -> Result<Option<String>, String> {
    conn.delete_property(win, property)
        .map_err(|err| err.to_string())?
        .check()
        .map_err(|err| err.to_string())?;

    conn.convert_selection(win, selection, utf8, property, x11rb::CURRENT_TIME)
        .map_err(|err| err.to_string())?
        .check()
        .map_err(|err| err.to_string())?;

    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    loop {
        if std::time::Instant::now() > deadline {
            return Err("timed out waiting for SelectionNotify".into());
        }
        match conn.poll_for_event().map_err(|err| err.to_string())? {
            Some(Event::SelectionNotify(ev)) => {
                return handle_selection_notify(conn, win, ev, utf8, incr, property);
            }
            Some(_) => {}
            None => std::thread::sleep(Duration::from_millis(10)),
        }
    }
}

fn handle_selection_notify(
    conn: &RustConnection,
    win: u32,
    ev: SelectionNotifyEvent,
    utf8: u32,
    incr: u32,
    property: u32,
) -> Result<Option<String>, String> {
    if ev.property == u32::from(AtomEnum::NONE) {
        return Ok(None);
    }

    let reply = conn
        .get_property(false, win, property, AtomEnum::ANY, 0, u32::MAX)
        .map_err(|err| err.to_string())?
        .reply()
        .map_err(|err| err.to_string())?;

    if reply.type_ == incr {
        return read_incr(conn, win, property, utf8);
    }

    if reply.type_ != utf8 && reply.type_ != u32::from(AtomEnum::STRING) {
        tracing::debug!(
            kind = "text",
            "unsupported selection type; skipping non-text payload"
        );
        let _ = conn.delete_property(win, property);
        return Ok(None);
    }

    let text = decode_bytes(&reply.value);
    let _ = conn.delete_property(win, property);
    Ok(Some(text))
}

fn read_incr(
    conn: &RustConnection,
    win: u32,
    property: u32,
    utf8: u32,
) -> Result<Option<String>, String> {
    conn.delete_property(win, property)
        .map_err(|err| err.to_string())?
        .check()
        .map_err(|err| err.to_string())?;

    let mut buf = Vec::new();
    let deadline = std::time::Instant::now() + Duration::from_secs(10);

    loop {
        if std::time::Instant::now() > deadline {
            return Err("INCR transfer timed out".into());
        }

        let mut saw_new_value = false;
        while std::time::Instant::now() < deadline {
            match conn.poll_for_event().map_err(|err| err.to_string())? {
                Some(Event::PropertyNotify(ev))
                    if ev.window == win
                        && ev.atom == property
                        && ev.state == Property::NEW_VALUE =>
                {
                    saw_new_value = true;
                    break;
                }
                Some(_) => {}
                None => std::thread::sleep(INCR_CHUNK_WAIT),
            }
        }
        if !saw_new_value {
            return Err("INCR PropertyNotify missing".into());
        }

        let reply = conn
            .get_property(false, win, property, AtomEnum::ANY, 0, u32::MAX)
            .map_err(|err| err.to_string())?
            .reply()
            .map_err(|err| err.to_string())?;

        if reply.value.is_empty() {
            let _ = conn.delete_property(win, property);
            break;
        }

        let _ = utf8; // chunks may use UTF8_STRING or STRING; accept bytes either way
        buf.extend_from_slice(&reply.value);
        conn.delete_property(win, property)
            .map_err(|err| err.to_string())?
            .check()
            .map_err(|err| err.to_string())?;
    }

    tracing::debug!(
        kind = "text",
        size = buf.len(),
        "completed X11 INCR transfer"
    );
    Ok(Some(decode_bytes(&buf)))
}

fn decode_bytes(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .trim_end_matches('\0')
        .to_string()
}
