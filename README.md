# ClipVault

Fast, private, always-on clipboard history for Windows and Linux.

ClipVault runs a tiny background daemon that captures clipboard changes (text,
HTML, images, file lists), stores them locally with full-text search, and opens
an on-demand history window via a global hotkey or tray icon.

> **Current release: v0.10.0** — privacy filters (OS formats, app blocklist,
> regex ignore), pause hotkey `Ctrl+Win+P`, plus the Tauri history UI. See
> [docs/ROADMAP.md](docs/ROADMAP.md).

## Goals

- **Private by default** — respect OS “do not store” clipboard signals, app
  blocklists, regex ignore rules (optional SQLCipher later)
- **Reliable** — daemon survives UI crashes; supervised watcher with backoff;
  single-instance; clean shutdown
- **Fast** — event-driven clipboard watching (no polling as the primary path);
  SQLite + FTS5; content-addressed blobs for large images
- **Cross-platform** — Windows and Linux (X11; Wayland via `wlr-data-control`
  where available)

## Architecture

Two processes:

| Process | Role |
|---------|------|
| `clipvault-daemon` | Always-on: watch clipboard, write DB, serve IPC |
| `clipvault-ui` | On-demand Tauri UI talking to the daemon over IPC |

IPC uses a versioned JSON protocol over a Unix domain socket (Linux) or named
pipe (Windows), restricted to the current user.

## Workspace

```
crates/core/                 shared model, storage, config, IPC, privacy filters
crates/platform/             ClipboardWatcher / Autostart / SourceApp traits
crates/platform/windows/     Win32 backends
crates/platform/linux/       X11 / Wayland backends
crates/daemon/               headless daemon binary + CLI
crates/ui/                   Tauri history UI (hotkey + tray)
```

## Build

Requirements: [Rust](https://rustup.rs/) (see `rust-toolchain.toml`). The UI
also needs the [Tauri/WebView2](https://v2.tauri.app/start/prerequisites/)
prerequisites on Windows.

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Daemon
cargo run -p clipvault-daemon -- run

# History UI
cargo run -p clipvault-ui

# CLI against a running daemon
cargo run -p clipvault-daemon -- ping
cargo run -p clipvault-daemon -- list
cargo run -p clipvault-daemon -- search hello
cargo run -p clipvault-daemon -- paste <id>
cargo run -p clipvault-daemon -- pin <id> --pinned true
cargo run -p clipvault-daemon -- pause
cargo run -p clipvault-daemon -- resume
```

## Hotkeys

| Shortcut | Action |
|----------|--------|
| `Ctrl+Win+V` / `Ctrl+Super+V` | Show / hide history |
| `Ctrl+Win+P` / `Ctrl+Super+P` | Pause / resume capture |

## Privacy config

In `config.toml` (written on first daemon start):

```toml
[privacy]
respect_os_formats = true
blocked_apps = ["KeePass", "1Password"]
ignore_regexes = ['(?i)password\\s*[:=]']
```

On Windows, ClipVault skips captures marked with
`ExcludeClipboardContentFromMonitorProcessing` or
`CanIncludeInClipboardHistory=0`, and records the clipboard owner exe path for
blocklist matching.

## Platform support (honest)

| Platform | Clipboard | Autostart | Notes |
|----------|-----------|-----------|-------|
| Windows 10/11 | Text + rich formats | HKCU Run | Primary Windows path |
| Linux X11 | Text (XFixes + INCR) | XDG + systemd `--user` | Primary Linux path |
| Linux Wayland (wlroots/KDE) | Planned (`wlr-data-control`) | Same | GNOME unsupported for direct capture |
| macOS | Not planned | — | Out of scope for 1.0 |

## License

Licensed under either of:

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE](LICENSE))

at your option.
