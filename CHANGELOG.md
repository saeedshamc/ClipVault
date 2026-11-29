# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.10.0] - 2026-11-29

### Added

- `[privacy]` config: `respect_os_formats`, `blocked_apps`, `ignore_regexes`
- Windows: honor `ExcludeClipboardContentFromMonitorProcessing` and
  `CanIncludeInClipboardHistory=0`; resolve clipboard owner exe for blocklists
- Pause/resume hotkey `Ctrl+Win+P` and tray menu action in the UI

## [0.9.0] - 2026-11-29

### Added

- Tauri 2 history UI (`clipvault-ui`) with tray icon
- Global hotkey `Ctrl+Win+V` / `Ctrl+Super+V` to show or hide history
- Keyboard-first UX: search, ↑↓, Enter paste, P pin, Delete, Esc hide
- Shared IPC client in `clipvault-core` for CLI and UI
- `pin` IPC/CLI command to pin or unpin history items

## [0.7.0] - 2026-11-29

### Added

- Content-addressed blob storage for large payloads
- Multi-format capture on Windows: text, HTML, RTF, PNG, file lists (`CF_HDROP`)
- Self-copy loop prevention around paste-back
- `paste <id>` IPC/CLI command to restore an item onto the system clipboard
  (Windows write-back in this release)
- Format helpers to infer item kind and offload large inline data

## [0.6.0] - 2026-11-29

### Added

- Linux X11 XFixes watcher (CLIPBOARD / optional PRIMARY) with INCR support
- XDG autostart + systemd `--user` unit templates

## [0.5.0] - 2026-11-29

### Added

- Single-instance, supervisor, graceful shutdown, file logging, HKCU autostart

## [0.4.0] - 2026-10-15

### Added

- Windows text watcher, daemon IPC, CLI

## [0.3.0] - 2026-10-15

### Added

- blake3 dedupe, size limits, retention

## [0.2.0] - 2026-10-15

### Added

- Core model, config, SQLite + FTS5

## [0.1.0] - 2026-10-15

### Added

- Repository foundation

[Unreleased]: https://github.com/saeedshamc/ClipVault/compare/v0.10.0...HEAD
[0.10.0]: https://github.com/saeedshamc/ClipVault/compare/v0.9.0...v0.10.0
[0.9.0]: https://github.com/saeedshamc/ClipVault/compare/v0.7.0...v0.9.0
[0.7.0]: https://github.com/saeedshamc/ClipVault/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/saeedshamc/ClipVault/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/saeedshamc/ClipVault/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/saeedshamc/ClipVault/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/saeedshamc/ClipVault/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/saeedshamc/ClipVault/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/saeedshamc/ClipVault/releases/tag/v0.1.0
