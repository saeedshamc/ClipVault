//! Windows-specific platform backends for ClipVault.

mod autostart;
mod clipboard_write;
mod watcher;

pub use autostart::WindowsAutostart;
pub use clipboard_write::set_clipboard;
pub use watcher::WindowsClipboardWatcher;
