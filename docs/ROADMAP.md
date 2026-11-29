# Roadmap

Milestone plan for ClipVault. Each version ends with a release commit and an
annotated tag. Items marked **stub** exist only as compile-time placeholders.

## Released

### v0.1.0 — Repo foundation

- Git hooks rejecting attribution trailers in commit messages
- Workspace layout, toolchain pin, dual license, CI, README

### v0.2.0 — Core model + storage

- Clipboard item model, TOML config, SQLite (WAL) with forward-only migrations
- FTS5 search, CRUD API, unit tests

### v0.3.0 — Dedupe + retention

- blake3 content hashing, pin-aware retention by count/age/total size
- Configurable size limits with skip-and-log for oversized items

### v0.4.0 — Windows watcher + daemon MVP

- Message-only window + `AddClipboardFormatListener` (text)
- Daemon IPC + CLI: `list`, `search`, `delete`, `clear`, `pause`, `resume`

### v0.5.0 — Reliability (Windows)

- Single-instance, supervised watcher restart, graceful shutdown, tracing logs
- HKCU Run autostart + `install-autostart` / `uninstall-autostart`

### v0.6.0 — Linux X11

- XFixes CLIPBOARD (optional PRIMARY), INCR transfers
- XDG autostart + optional systemd user unit

### v0.7.0 — Rich formats

- Images, HTML/RTF, file lists, blob storage, multi-format items
- Self-copy loop prevention, paste-back from history (Windows write-back)

### v0.9.0 — Tauri UI

- Global hotkey `Ctrl+Win+V` / `Ctrl+Super+V`, search, pin/delete
- Keyboard-first list, tray menu, light/dark via `prefers-color-scheme`
- Shared IPC client in `clipvault-core` for CLI + UI

### v0.10.0 — Privacy

- OS privacy clipboard formats (Windows), app blocklist, regex ignore rules
- Pause hotkey `Ctrl+Win+P` / tray toggle
- Optional SQLCipher deferred

## Planned

### v0.11.0 — Wayland

- `wlr-data-control`, compositor detection, documented GNOME fallbacks

### v0.12.0 — Packaging

- Windows installer (NSIS or WiX), Linux `.deb` + AppImage

### v1.0.0 — Hardening

- Fuzz/stress tests, DB recovery, soak script, full docs, history audit
- Optional SQLCipher with OS keychain

## Open issues / intentional stubs

| Location | Stub | Target milestone |
|----------|------|------------------|
| SQLCipher / OS keychain | Not implemented | v1.0.0 |
| Linux paste-back / rich format capture | Text-oriented X11 path | later |
| Wayland capture | Not implemented | v0.11.0 |
