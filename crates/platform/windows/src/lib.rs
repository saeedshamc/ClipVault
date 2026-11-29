//! Windows-specific platform backends for ClipVault.

mod autostart;
mod watcher;

pub use autostart::WindowsAutostart;
pub use watcher::WindowsClipboardWatcher;
