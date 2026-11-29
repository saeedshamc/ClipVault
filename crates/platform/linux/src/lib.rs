//! Linux-specific platform backends for ClipVault.

mod autostart;
mod watcher;

pub use autostart::LinuxAutostart;
pub use watcher::LinuxClipboardWatcher;
