//! Tauri commands that talk to the ClipVault daemon over IPC.

use clipvault_core::ipc::{Command, ItemSummary, Request, ResponseBody, ResponseResult};
use clipvault_core::ipc_call;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct UiItem {
    pub id: i64,
    pub kind: String,
    pub pinned: bool,
    pub total_size: u64,
    pub text: String,
    pub source_app: Option<String>,
    pub last_used_at: String,
}

impl From<ItemSummary> for UiItem {
    fn from(item: ItemSummary) -> Self {
        Self {
            id: item.id,
            kind: item.kind.as_str().to_string(),
            pinned: item.pinned,
            total_size: item.total_size,
            text: item.searchable_text,
            source_app: item.source_app,
            last_used_at: item.last_used_at,
        }
    }
}

fn map_items(result: ResponseResult) -> Result<Vec<UiItem>, String> {
    match result {
        ResponseResult::Items { items } => Ok(items.into_iter().map(UiItem::from).collect()),
        other => Err(format!("unexpected response: {other:?}")),
    }
}

fn call_cmd(cmd: Command) -> Result<ResponseResult, String> {
    let resp = ipc_call(&Request::new(1, cmd)).map_err(|err| err.to_string())?;
    match resp.body {
        ResponseBody::Ok { result } => Ok(result),
        ResponseBody::Err { error } => Err(error),
    }
}

#[tauri::command]
pub fn list_items(limit: Option<u32>) -> Result<Vec<UiItem>, String> {
    let result = call_cmd(Command::List {
        limit: limit.unwrap_or(80),
        offset: 0,
    })?;
    map_items(result)
}

#[tauri::command]
pub fn search_items(query: String, limit: Option<u32>) -> Result<Vec<UiItem>, String> {
    let result = call_cmd(Command::Search {
        query,
        limit: limit.unwrap_or(80),
    })?;
    map_items(result)
}

#[tauri::command]
pub fn paste_item(id: i64) -> Result<(), String> {
    let _ = call_cmd(Command::Paste { id })?;
    Ok(())
}

#[tauri::command]
pub fn delete_item(id: i64) -> Result<(), String> {
    let _ = call_cmd(Command::Delete { id })?;
    Ok(())
}

#[tauri::command]
pub fn pin_item(id: i64, pinned: bool) -> Result<(), String> {
    let _ = call_cmd(Command::Pin { id, pinned })?;
    Ok(())
}

#[tauri::command]
pub fn daemon_status() -> Result<String, String> {
    match call_cmd(Command::Status)? {
        ResponseResult::Status {
            paused,
            item_count,
            total_bytes,
        } => Ok(format!(
            "paused={paused} items={item_count} bytes={total_bytes}"
        )),
        _ => Ok("ok".into()),
    }
}

#[tauri::command]
pub fn pause_capture() -> Result<(), String> {
    let _ = call_cmd(Command::Pause)?;
    Ok(())
}

#[tauri::command]
pub fn resume_capture() -> Result<(), String> {
    let _ = call_cmd(Command::Resume)?;
    Ok(())
}

/// Toggle capture pause; returns the new paused state.
#[tauri::command]
pub fn toggle_pause() -> Result<bool, String> {
    let currently_paused = match call_cmd(Command::Status)? {
        ResponseResult::Status { paused, .. } => paused,
        _ => false,
    };
    if currently_paused {
        let _ = call_cmd(Command::Resume)?;
        Ok(false)
    } else {
        let _ = call_cmd(Command::Pause)?;
        Ok(true)
    }
}

#[tauri::command]
pub fn get_hotkey_label() -> String {
    crate::DEFAULT_HOTKEY.to_string()
}

#[tauri::command]
pub fn get_pause_hotkey_label() -> String {
    crate::PAUSE_HOTKEY.to_string()
}
